//! One Shale, one window per vault.
//!
//! The process that opens a vault claims it (an exclusive `flock` on
//! `.shale/lock`) and keeps the claim for the life of the process; a second
//! Shale pointed at the same vault finds the door shut and says so. Inside
//! this process the same claim is kept in a registry, so a second window on
//! the same vault focuses the first instead of starting a second watcher,
//! index and MCP channel beside it. Opening another vault opens another
//! window in the same process — which is what makes the vault switcher cheap,
//! and what keeps the whole app to one copy of the binary, one allocation
//! pool, and one set of background threads.

use std::collections::HashMap;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use anyhow::{Context as _, Result};
use gpui::{
    App, AppContext as _, BorrowAppContext, Bounds, Entity, TitlebarOptions, WindowBounds,
    WindowHandle, WindowOptions, px, size,
};
use shale_core::{Config, RecentVaults, Vault};

use gpui::{Context, PathPromptOptions, Window};

use crate::acts::{ChangeVault, NewWindow};
use crate::identity;
use crate::picker::PickerItem;

use super::PickerTarget;
use super::services::{VaultServices, start_watcher};
use super::{Workspace, vault_title};

/// What the first window does beyond simply existing: `--note`, `--graph`,
/// `--split`, `--open-after`. Later windows just open the vault.
#[derive(Default)]
pub(crate) struct OpenOptions {
    pub(crate) note: Option<PathBuf>,
    pub(crate) graph: bool,
    pub(crate) split: bool,
    pub(crate) open_after: Option<u64>,
}

/// Where the recent-vault list lives. The default is the XDG state directory
/// (`RecentVaults::store_path`); the tests point it at a temp dir so a test
/// run never edits anyone's real memory.
pub(crate) struct RecentStore(pub(crate) PathBuf);

impl gpui::Global for RecentStore {}

pub(crate) fn recent_store(cx: &App) -> PathBuf {
    if let Some(store) = cx.try_global::<RecentStore>() {
        return store.0.clone();
    }
    // The test binary never edits anyone's memory. A test that opens a vault
    // window without setting `RecentStore` lands on a per-run temp file instead
    // of the real store — the leak this guards is a scratch vault showing up in
    // a person's actual recent list, and the next start failing on it.
    #[cfg(test)]
    {
        static FALLBACK: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
        FALLBACK
            .get_or_init(|| {
                std::env::temp_dir().join(format!("shale-recent-test-{}.toml", std::process::id()))
            })
            .clone()
    }
    #[cfg(not(test))]
    RecentVaults::store_path()
}

pub(crate) struct VaultWindows {
    /// Canonical vault root → its windows. More than one window can show a
    /// vault; what stays single is everything in `services` below.
    windows: HashMap<PathBuf, Vec<WindowHandle<Workspace>>>,
    /// Canonical vault root → the vault's shared services: one index, one
    /// watcher walk, one live MCP channel per vault, however many windows.
    /// Dropped with the vault's last window, which is what stops the loops
    /// and takes the MCP lockfile down.
    services: HashMap<PathBuf, Entity<VaultServices>>,
    /// The startup screen, when this run opened one (roadmap P4.20). It is not a window
    /// on a vault, so it sits beside the map rather than in it — but the registry still
    /// owns the handle, which is what lets the termination watcher close it like any
    /// other window (EDGE-V16).
    startup: Option<gpui::WindowHandle<crate::vault_open::VaultOpen>>,
    /// The open claim handles. Dropping one releases the lock, so these live
    /// exactly as long as the registry — which lives as long as the run.
    _claims: HashMap<PathBuf, Claim>,
    /// The first window's options, kept so a `--split` startup splits only
    /// the window it started in.
    first: bool,
    /// The process's one termination watcher (see [`super::exit::spawn_watcher`]).
    /// The registry owns it because a gpui task is cancelled when its handle
    /// drops, and the wait has to outlive every window.
    _termination: Option<gpui::Task<()>>,
}

impl VaultWindows {
    pub(crate) fn new() -> Self {
        Self {
            windows: HashMap::new(),
            startup: None,
            _termination: None,
            services: HashMap::new(),
            _claims: HashMap::new(),
            first: true,
        }
    }
}

impl VaultWindows {
    /// Keep the process's one termination watcher alive for the run: a gpui
    /// task is cancelled when its handle drops, and the registry outlives
    /// every window the wait spans (see [`super::exit::spawn_watcher`]).
    pub(crate) fn set_termination_watcher(&mut self, task: gpui::Task<()>) {
        self._termination = Some(task);
    }

    /// Every window this process holds, across every vault: what `:qall` walks and
    /// what `:wall` writes. The registry is the only place that knows them all — a
    /// window can see its own tabs, but not its siblings'.
    pub(crate) fn all_windows(cx: &gpui::App) -> Vec<gpui::WindowHandle<Workspace>> {
        cx.try_global::<VaultWindows>()
            .map(|registry| registry.windows.values().flatten().copied().collect())
            .unwrap_or_default()
    }
}

impl gpui::Global for VaultWindows {}

#[cfg(test)]
impl VaultWindows {
    /// How many windows show a vault, and whether its services are up: what
    /// the multi-window tests read to check the sharing is real.
    pub(crate) fn window_count(&self, root: &Path) -> usize {
        self.windows.get(root).map_or(0, |v| v.len())
    }
    pub(crate) fn services_up(&self, root: &Path) -> bool {
        self.services.contains_key(root)
    }
}

/// Where a claim's label ends, and where the Windows lock byte sits.
///
/// The label (a pid and a hostname, a few dozen bytes) is written at offset 0
/// and never reaches this far; the lock starts here and never reaches back.
/// That separation is what makes the label *readable*: a Windows byte-range lock
/// blocks reads of the locked span from every other handle, including the one a
/// second Shale would use to look up who holds the vault — so a lock laid over
/// byte 0 means the refusal can never name the holder it is refusing. Unix
/// `flock` is advisory and blocks nothing, but the label budget is kept the same
/// on both so one format is written and read everywhere.
const CLAIM_LOCK_OFFSET: u64 = 4096;
/// The label's budget: it has to stay clear of [`CLAIM_LOCK_OFFSET`], and a pid
/// plus a 255-byte hostname always does. The cap is here so a longer label some
/// future version writes cannot silently walk into the locked span.
const CLAIM_LABEL_MAX: usize = CLAIM_LOCK_OFFSET as usize - 1;
/// How wide the Windows lock is. One byte would mean "held" on its own; a KiB
/// keeps the overlap with an older Shale's lock (which spanned from byte 0 for
/// 1 MiB) so the two versions still refuse each other across an upgrade.
#[cfg(windows)]
const CLAIM_LOCK_LEN: u32 = 1024;

/// The `OVERLAPPED` naming the claim's byte range.
///
/// Both the lock and the unlock hand over one of these: `UnlockFileEx` releases
/// only the span it is given, so an offset that does not match the lock leaves
/// the vault claimed. The offset pair sits inside a nested anonymous union in
/// `windows-sys`, so it is assembled here once rather than spelled out at both
/// call sites. It is returned by value and bound to a local at each call, which
/// is what keeps it alive across the FFI call — `LockFileEx` faults on a NULL
/// `OVERLAPPED` on real Windows builds despite what MSDN says, verified with a
/// standalone probe.
#[cfg(windows)]
fn claim_overlap() -> windows_sys::Win32::System::IO::OVERLAPPED {
    use windows_sys::Win32::System::IO::{OVERLAPPED, OVERLAPPED_0, OVERLAPPED_0_0};
    OVERLAPPED {
        Internal: 0,
        InternalHigh: 0,
        Anonymous: OVERLAPPED_0 {
            Anonymous: OVERLAPPED_0_0 {
                Offset: (CLAIM_LOCK_OFFSET & 0xFFFF_FFFF) as u32,
                OffsetHigh: (CLAIM_LOCK_OFFSET >> 32) as u32,
            },
        },
        hEvent: std::ptr::null_mut(),
    }
}

/// The machine this process is on, as the claim file records it.
///
/// The pid alone stopped being enough once a vault could live in a synced
/// folder: a pid from another machine is a number nobody can act on, and the
/// one thing the user *can* do — go close the other Shale — depends on knowing
/// which machine holds the door. Windows names the machine through the
/// environment (`COMPUTERNAME` is set for every session); unix asks the kernel,
/// and `libc` is already the unix dependency the claim is built on.
#[cfg(any(unix, windows))]
pub(crate) fn host_name() -> Option<String> {
    #[cfg(windows)]
    {
        std::env::var("COMPUTERNAME")
            .ok()
            .map(|host| host.trim().to_string())
            .filter(|host| !host.is_empty())
    }
    #[cfg(unix)]
    {
        // `_POSIX_HOST_NAME_MAX` is 255, so 256 bytes cannot be too small and
        // no platform-specific constant has to be named.
        let mut buf = [0u8; 256];
        if unsafe { libc::gethostname(buf.as_mut_ptr() as *mut libc::c_char, buf.len()) } != 0 {
            return None;
        }
        let host = buf
            .split(|byte| *byte == 0)
            .next()
            .and_then(|name| std::str::from_utf8(name).ok())
            .unwrap_or_default()
            .trim()
            .to_string();
        (!host.is_empty()).then_some(host)
    }
}

/// Who a claim file says holds the vault, as read back by [`read_holder`].
#[cfg(any(unix, windows))]
#[derive(Debug, Default, PartialEq, Eq)]
struct Holder {
    /// The claiming process's id. `None` when the file is empty or unreadable:
    /// a claim held by a test, or one whose writer died before labelling it.
    pid: Option<u32>,
    /// The machine that wrote it. `None` when the file carries only a pid,
    /// which is the shape an older Shale writes.
    host: Option<String>,
}

/// Read the claim file. It never fails: a claim that cannot be read is still a
/// claim somebody holds, and the refusal has to be sayable regardless.
///
/// The read is capped at the label's own budget rather than run to EOF with
/// whatever buffer the standard library picks: on Windows a read whose buffer
/// reaches into the locked span fails outright, so a reader asking for 8 KiB of
/// a 13-byte file gets `ERROR_LOCK_VIOLATION` instead of the label. Staying
/// under [`CLAIM_LOCK_OFFSET`] is what makes the holder readable at all.
#[cfg(any(unix, windows))]
fn read_holder(path: &Path) -> Holder {
    use std::io::Read as _;
    let Ok(file) = std::fs::File::open(path) else {
        return Holder::default();
    };
    let mut text = String::new();
    if file
        .take(CLAIM_LABEL_MAX as u64)
        .read_to_string(&mut text)
        .is_err()
    {
        return Holder::default();
    }
    let mut lines = text.lines().map(str::trim);
    Holder {
        pid: lines.next().and_then(|pid| pid.parse::<u32>().ok()),
        host: lines
            .next()
            .filter(|host| !host.is_empty())
            .map(str::to_string),
    }
}

/// The sentence that explains a refused claim, naming the machine when the
/// claim file names one.
///
/// A foreign hostname changes what the user can do about it: no window closed
/// *here* will free the vault, because the other Shale is on another machine
/// sharing the folder — which is exactly what a synced `.shale/` produces. The
/// message says so rather than leaving the user hunting for a window that does
/// not exist.
#[cfg(any(unix, windows))]
fn claim_refusal(holder: &Holder) -> String {
    let here = host_name();
    let named = match (&holder.pid, &holder.host) {
        (Some(pid), Some(host)) if here.as_deref() == Some(host.as_str()) => {
            format!(" (pid {pid} here)")
        }
        (Some(pid), Some(host)) => format!(" (pid {pid} on {host})"),
        (Some(pid), None) => format!(" (pid {pid})"),
        (None, Some(host)) => format!(" (on {host})"),
        (None, None) => String::new(),
    };
    let tail = match here.as_deref() {
        Some(here) if holder.host.as_deref().is_some_and(|host| host != here) => {
            " — that Shale runs on another machine over a synced folder; close it there, or keep `.shale/` out of the sync"
        }
        _ => " — close that one first",
    };
    format!("this vault is already open in another Shale{named}{tail}")
}

/// Label the claim after taking it: this pid on line 1, this machine on line 2.
///
/// The rewrite is exact (`set_len` to what was written) because the file is
/// opened without truncating — truncating at open would erase the *holder's*
/// label before the lock tells us there is a holder — and a stale tail from a
/// longer previous label would otherwise read back as a wrong machine. Never
/// fatal: a claim that is held but unlabelled is still a held claim.
#[cfg(any(unix, windows))]
fn write_claim(file: &mut File) {
    use std::io::{Seek as _, Write as _};
    let mut host = host_name().unwrap_or_default();
    // The label has to end before the lock byte. A hostname long enough to
    // reach it is shortened rather than allowed to lock the label away, and the
    // cut is floored to a character boundary so a non-ASCII name cannot panic.
    let room = CLAIM_LABEL_MAX - format!("{}\n\n", std::process::id()).len();
    if host.len() > room {
        let mut end = room;
        while !host.is_char_boundary(end) {
            end -= 1;
        }
        host.truncate(end);
    }
    let text = format!("{}\n{host}\n", std::process::id());
    let _ = file.rewind();
    let _ = file.write_all(text.as_bytes());
    let _ = file.set_len(text.len() as u64);
    let _ = file.flush();
}

/// Claim the vault for this process: an exclusive `flock` on `.shale/lock`.
/// The kernel drops it when the process dies, however it dies, so a crashed
/// Shale never leaves a vault unopenable; a live one holds the door shut.
/// The file itself records the pid and the machine so a human can see who
/// holds it — see [`write_claim`] and [`claim_refusal`].
#[cfg(unix)]
pub(crate) fn claim_vault(root: &Path) -> Result<Option<Claim>> {
    use std::os::unix::fs::OpenOptionsExt;
    use std::os::unix::io::AsRawFd;
    let path = root.join(".shale").join("lock");
    std::fs::create_dir_all(path.parent().unwrap())
        .with_context(|| format!("open {}", path.parent().unwrap().display()))?;
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .mode(0o644)
        .open(&path)
        .with_context(|| format!("open {}", path.display()))?;
    if unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0 {
        anyhow::bail!("{}", claim_refusal(&read_holder(&path)));
    }
    write_claim(&mut file);
    Ok(Some(Claim(file)))
}

/// The claim on Windows: `LockFileEx`, the byte-range lock the kernel drops
/// with the handle, however the process dies — the same guarantee `flock`
/// gives on unix. The lock is exclusive to *other* processes, not to this
/// one, so the share mode stays open (the file is Shale's own, and a second
/// window in the same process reads it too); it is the lock, not the open,
/// that says "another Shale has this vault".
#[cfg(windows)]
pub(crate) fn claim_vault(root: &Path) -> Result<Option<Claim>> {
    use std::os::windows::fs::OpenOptionsExt;
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::Foundation::{ERROR_LOCK_VIOLATION, GetLastError, HANDLE};
    use windows_sys::Win32::Storage::FileSystem::{
        FILE_SHARE_READ, FILE_SHARE_WRITE, LOCKFILE_EXCLUSIVE_LOCK, LOCKFILE_FAIL_IMMEDIATELY,
        LockFileEx,
    };

    let path = root.join(".shale").join("lock");
    std::fs::create_dir_all(path.parent().unwrap())
        .with_context(|| format!("open {}", path.parent().unwrap().display()))?;
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
        .open(&path)
        .with_context(|| format!("open {}", path.display()))?;

    // The lock sits at `CLAIM_LOCK_OFFSET`, past the label, so a second Shale
    // can still read who holds the vault: a byte-range lock blocks reads of the
    // locked span from every other handle, and a lock laid over byte 0 would
    // hide the very pid the refusal is trying to name. `claim_overlap` names the
    // range, and the local keeps it alive across the call.
    let mut ov = claim_overlap();
    let locked = unsafe {
        LockFileEx(
            file.as_raw_handle() as HANDLE,
            LOCKFILE_EXCLUSIVE_LOCK | LOCKFILE_FAIL_IMMEDIATELY,
            0,
            CLAIM_LOCK_LEN,
            0,
            &mut ov,
        )
    };
    if locked == 0 {
        if unsafe { GetLastError() } == ERROR_LOCK_VIOLATION {
            anyhow::bail!("{}", claim_refusal(&read_holder(&path)));
        }
        anyhow::bail!("could not claim the vault lock ({})", path.display());
    }

    write_claim(&mut file);
    // The claim lives as long as the returned guard does, exactly like the
    // unix one: dropping it (vault services gone, process exiting) releases
    // the lock.
    Ok(Some(Claim(file)))
}

/// The claim's handle on Windows. The lock belongs to the OS handle, not to
/// the `File`, so a plain `File` drop would close the handle and release the
/// lock without unlocking first; this guard unlocks, then lets the `File`
/// close. An unclean exit is the kernel's job either way — which is the
/// whole point of the claim.
#[cfg(windows)]
pub(crate) struct Claim(File);

#[cfg(windows)]
impl Drop for Claim {
    fn drop(&mut self) {
        use std::os::windows::io::AsRawHandle;
        use windows_sys::Win32::Storage::FileSystem::UnlockFileEx;
        // Same range as the lock — `UnlockFileEx` releases only the span it is
        // handed, so an offset that does not match would leave the vault claimed
        // until the handle closes.
        let mut ov = claim_overlap();
        unsafe {
            UnlockFileEx(
                self.0.as_raw_handle() as windows_sys::Win32::Foundation::HANDLE,
                0,
                CLAIM_LOCK_LEN,
                0,
                &mut ov,
            );
        }
    }
}

/// On unix the claim *is* the open file: dropping it closes the descriptor,
/// and the kernel drops the `flock` with it. The handle is never read for the
/// same reason it is held — its job is to stay alive until the claim goes, not
/// to answer questions — so the field is marked rather than renamed.
#[cfg(unix)]
pub(crate) struct Claim(#[allow(dead_code)] File);

/// Any other platform: no claim, no lock. (macOS and Linux take the `flock`
/// path above; this arm only exists so the code still builds elsewhere.)
#[cfg(not(any(unix, windows)))]
pub(crate) type Claim = File;

#[cfg(not(any(unix, windows)))]
pub(crate) fn claim_vault(_root: &Path) -> Result<Option<Claim>> {
    Ok(None)
}

/// Open `vault_path` in a window — this process's window for that vault, if
/// it already has one. Returns the window, or the reason the vault cannot be
/// opened (claimed elsewhere, unreadable, not a directory).
pub(crate) fn open_vault_window(
    vault_path: &Path,
    options: OpenOptions,
    cx: &mut App,
) -> Result<WindowHandle<Workspace>> {
    let root = vault_path
        .canonicalize()
        .with_context(|| format!("{} is not a vault", vault_path.display()))?;
    anyhow::ensure!(root.is_dir(), "{} is not a directory", root.display());

    // Already open here: focus the first window rather than opening a
    // second one. The switcher's job is to *find* a vault; `:new-window`
    // is the way to ask for another window on one you are already looking
    // at, and that path reuses the services below instead of starting a
    // second watcher, index pass and MCP channel beside them.
    if let Some(first) = cx
        .global::<VaultWindows>()
        .windows
        .get(&root)
        .and_then(|v| v.first())
        .cloned()
    {
        // Deferred: the window we found may be the very window this call is
        // running inside (picking `here` does that), and gpui refuses
        // re-entering a window already on the stack.
        let found = first;
        cx.defer(move |cx| {
            let _ = found.update(cx, |_, window, _| window.activate_window());
            cx.activate(true);
        });
        return Ok(first);
    }

    // The claim: this process may already hold it — `main` claims the vault
    // before the GUI exists, so a vault owned by *another* process is refused
    // with a clean exit rather than a window that opens and closes. Only a
    // vault this run has not claimed yet needs claiming here.
    let held = cx.global::<VaultWindows>()._claims.contains_key(&root);
    let vault = Rc::new(Vault::open(&root).context("opening vault")?);
    let claim = if held { None } else { claim_vault(&root)? };
    let (config, source, config_warnings) =
        Config::load_or_create(vault.root()).context("loading config")?;
    tracing::info!(?source, path = %Config::path(vault.root()).display(), "config");
    for warning in &config_warnings {
        tracing::warn!("config: {warning}");
    }
    let config = Rc::new(config);

    // Remember the vault for the picker and for the next no-argument start.
    let store = recent_store(cx);
    let mut recent = RecentVaults::load_from(&store);
    recent.touch(&root);
    if let Err(e) = recent.save_to(&store) {
        // A memory that will not save is not a reason not to open a note.
        tracing::warn!(error = %e, path = %store.display(),
            "could not record the vault in the recent list");
    }

    // The vault's services come before any window: one index, one watcher
    // walk, one live MCP channel for the vault, shared by every window it
    // gets now or later.
    let services = cx.new(|cx| VaultServices::new(vault, config, cx));
    // The vault can change while Shale is open — Obsidian, git, another
    // terminal — so the tree and the open note follow the disk. One walk,
    // fanned out to every window on the vault.
    start_watcher(&services, cx);

    let window = build_window(&services, &root, options, cx)?;

    // A config this Shale had to read leniently gets one line on the status
    // bar: the vault opened, and the window says what it left unread.
    if !config_warnings.is_empty() {
        let message = match config_warnings.as_slice() {
            [only] => format!("config: {only}"),
            many => format!("config: {} (+{} more)", many[0], many.len() - 1),
        };
        let _ = window.update(cx, |ws, _window, cx| ws.say(message, cx));
    }

    cx.update_global::<VaultWindows, _>(|g, _cx| {
        g.windows.entry(root.clone()).or_default().push(window);
        g.services.insert(root.clone(), services);
        if let Some(claim) = claim {
            g._claims.insert(root, claim);
        }
    });
    Ok(window)
}

/// Another window on a vault this process is already showing (`:new-window`).
/// The services are reused as-is: no second watcher, no second index pass,
/// no second MCP port — which is the whole reason this is allowed where a
/// second *process* is refused.
pub(crate) fn open_extra_window(root: &Path, cx: &mut App) -> Result<WindowHandle<Workspace>> {
    let root = root
        .canonicalize()
        .with_context(|| format!("{} is not a vault", root.display()))?;
    let services = cx
        .global::<VaultWindows>()
        .services
        .get(&root)
        .cloned()
        .ok_or_else(|| anyhow::anyhow!("this vault has no windows to add to"))?;
    let window = build_window(&services, &root, OpenOptions::default(), cx)?;
    cx.update_global::<VaultWindows, _>(|g, _cx| {
        g.windows.entry(root).or_default().push(window);
    });
    Ok(window)
}

/// The window-shaped half of opening a vault: the workspace, the frame, and
/// the registrations that tie the two to the vault's services. `--note`,
/// `--graph` and `--split` only mean anything to the first window, which is
/// what `first` says.
fn build_window(
    services: &Entity<VaultServices>,
    root: &Path,
    options: OpenOptions,
    cx: &mut App,
) -> Result<WindowHandle<Workspace>> {
    let workspace = cx.new(|cx| Workspace::new_with(services.clone(), cx));
    let ws_for_build = workspace.clone();
    let first = {
        let g = cx.global::<VaultWindows>();
        g.first
    };

    // Where this window sat last time it held this session slot. The window
    // has already claimed its slot (inside `new_with`), so the answer is in
    // the file the services read at startup; a slot with no memory, or one
    // whose rect lands on no display at all, opens centered like any first
    // window.
    let slot = workspace.read_with(cx, |ws, _cx| ws.session_slot());
    let remembered = services
        .read_with(cx, |s, _cx| s.session_at(slot))
        .and_then(|session| session.window);
    let window_bounds = remembered
        .as_ref()
        .and_then(|geom| restored_bounds(geom, cx))
        .unwrap_or_else(|| {
            WindowBounds::Windowed(Bounds::centered(None, size(px(1200.), px(800.)), cx))
        });

    let initial_note = options.note.clone();
    let vault_name = vault_title(root);
    let window = cx
        .open_window(
            WindowOptions {
                titlebar: Some(TitlebarOptions {
                    title: Some(vault_name.into()),
                    ..Default::default()
                }),
                // Filed under its own name rather than under whatever the
                // window manager guesses: X11 reads this as WM_CLASS, Wayland
                // as the xdg app_id, and `assets/shale.desktop` repeats it in
                // StartupWMClass so the desktop can find the entry, and
                // through it the mark (§13).
                app_id: Some(identity::APP_ID.into()),
                // The mark itself, for the one toolkit that takes it from the
                // program. A Wayland desktop gets the same mark from the
                // `.desktop` entry instead.
                #[cfg(target_os = "linux")]
                icon: Some(identity::window_icon(64)),
                window_bounds: Some(window_bounds),
                ..Default::default()
            },
            move |window, cx| {
                cx.activate(true);
                // The pointer's position over the note can open a popup, and a
                // popup taking the keyboard is a focus change, so that part of
                // the window is wired up here, where there is a window.
                ws_for_build.update(cx, |ws, cx| ws.attach_window(window, cx));
                if let Some(note) = initial_note.clone() {
                    ws_for_build.update(cx, |ws, cx| ws.open_note(&note, cx));
                }
                if options.graph {
                    ws_for_build.update(cx, |ws, cx| ws.open_graph(cx));
                }
                ws_for_build
            },
        )
        .map_err(|_| anyhow::anyhow!("the window could not be opened"))?;

    // The workspace learns which window is its own, so quitting closes that
    // window and not the whole run.
    let _ = window.update(cx, |ws, _window, _cx| ws.set_self_window(window));

    // Whatever the window came up on holds the keyboard from the first frame,
    // so the very first keystroke after launch is an edit and not an ignored
    // key. Not `focus_editor`: a session that ended on the graph tab comes
    // back to the graph tab, and the keyboard has to be where the frame is.
    let _ = window.update(cx, |ws, window, cx| {
        if first && options.split {
            ws.split_pane(crate::workspace::panes::SplitDir::Row, false, window, cx);
        }
        ws.focus_active_tab(window, cx)
    });

    if first {
        cx.update_global::<VaultWindows, _>(|g, _cx| g.first = false);
        if let Some(secs) = options.open_after {
            let ws = workspace.clone();
            let note = options
                .note
                .clone()
                .unwrap_or_else(|| PathBuf::from("Welcome.md"));
            cx.spawn(async move |cx| {
                cx.background_executor()
                    .timer(std::time::Duration::from_secs(secs))
                    .await;
                ws.update(cx, |ws, cx| ws.open_note(&note, cx));
            })
            .detach();
        }
    }

    // When the window closes — by quit, by the compositor, by the last tab's
    // `:q` — the registry forgets *this* window. The vault's services and the
    // claim file go only with the last one (see [`forget_window`]).
    cx.observe_release(&workspace, |ws, cx| {
        // The slot frees for the next window — its memory stays in the file,
        // so the next claimant wakes up in this room.
        let root = ws.vault_root().to_path_buf();
        if let Some(services) = cx.global::<VaultWindows>().services.get(&root).cloned() {
            services.update(cx, |s, _cx| s.release_slot(ws.session_slot));
        }
        forget_window(&root, ws.self_window, cx)
    })
    .detach();
    Ok(window)
}

/// Note the startup screen, so the run's one termination watcher can close it too.
pub(crate) fn set_startup_window(
    window: gpui::WindowHandle<crate::vault_open::VaultOpen>,
    cx: &mut App,
) {
    cx.update_global::<VaultWindows, _>(|g, _cx| g.startup = Some(window));
}

/// Whether the startup screen is still on screen. The test asks it after `escape` and
/// after a refusal: a screen that let go of the registry without saying so would keep a
/// run alive on an invisible window.
#[cfg(test)]
pub(crate) fn has_startup_window(cx: &App) -> bool {
    cx.try_global::<VaultWindows>()
        .is_some_and(|reg| reg.startup.is_some())
}

/// Forget the startup screen once it is gone, so the watcher never holds a dead handle.
pub(crate) fn clear_startup_window(
    window: gpui::WindowHandle<crate::vault_open::VaultOpen>,
    cx: &mut App,
) {
    cx.update_global::<VaultWindows, _>(|g, _cx| {
        if g.startup
            .is_some_and(|held| held.window_id() == window.window_id())
        {
            g.startup = None;
        }
    });
}

/// The startup screen this run opened, if any. The termination watcher takes it.
pub(crate) fn take_startup_window(
    cx: &mut App,
) -> Option<gpui::WindowHandle<crate::vault_open::VaultOpen>> {
    cx.update_global::<VaultWindows, _>(|g, _cx| g.startup.take())
}

/// Seed the registry with a claim taken before the run began (see [`main`]).
///
/// The key is the **canonical** root, because that is the key every later
/// lookup uses: `open_vault_window` canonicalizes before consulting the
/// registry. The startup path arrives from the recent list, which deliberately
/// stores the displayable spelling — on Windows, the same folder without the
/// verbatim `\\?\` prefix. Seeding with the path as spelled misses the run's
/// own claim, the next `claim_vault` then collides with this process's own
/// handle, and the vault is refused with a message naming the very pid that
/// holds it (which is how a normal Windows start landed on the vault picker
/// with every row refusing the same way).
pub(crate) fn seed_claim(root: PathBuf, claim: Option<Claim>, cx: &mut App) {
    if let Some(claim) = claim {
        let root = root.canonicalize().unwrap_or(root);
        cx.update_global::<VaultWindows, _>(|g, _cx| {
            g._claims.insert(root, claim);
        });
    }
}

/// The stored frame, turned back into a `WindowBounds` — if it is worth
/// honoring. A rect too small to be a real window, or one that intersects no
/// display (the monitor it lived on is gone), is dropped: the window opens
/// centered rather than unreachable. `maximized` keeps its rect as the
/// restore size, which is what the platforms want back.
fn restored_bounds(geom: &shale_core::session::WindowGeom, cx: &App) -> Option<WindowBounds> {
    if geom.w < 200. || geom.h < 150. {
        return None;
    }
    let bounds = Bounds {
        origin: gpui::point(px(geom.x), px(geom.y)),
        size: size(px(geom.w), px(geom.h)),
    };
    let on_screen = cx.displays().iter().any(|d| d.bounds().intersects(&bounds));
    if !on_screen {
        return None;
    }
    Some(if geom.maximized {
        WindowBounds::Maximized(bounds)
    } else {
        WindowBounds::Windowed(bounds)
    })
}

/// Forget one window when it closes. The vault's services and the claim
/// file go only with the vault's *last* window: dropping the services entity
/// stops the watcher, index and backup loops (they hold weak handles) and
/// takes the MCP lockfile down with it, and dropping the claim file releases
/// the flock, so the vault is openable again — here or by another process.
pub(crate) fn forget_window(
    vault_root: &Path,
    window: Option<WindowHandle<Workspace>>,
    cx: &mut App,
) {
    let root = vault_root
        .canonicalize()
        .unwrap_or_else(|_| vault_root.to_path_buf());
    cx.update_global::<VaultWindows, _>(|g, _cx| {
        if let Some(windows) = g.windows.get_mut(&root) {
            if let Some(window) = window {
                windows.retain(|w| w.window_id() != window.window_id());
            }
            if windows.is_empty() {
                g.windows.remove(&root);
                g.services.remove(&root);
                g._claims.remove(&root);
            }
        } else {
            // No window list left to consult: release whatever else is held.
            g.services.remove(&root);
            g._claims.remove(&root);
        }
    });
}

/// One vault's row, as both the switcher and the startup screen draw it: the folder's
/// name leading, its path dimmed behind, and `here` marked when it is the vault the
/// asking window already shows. Shared so the two screens cannot drift apart.
pub(crate) fn vault_item(path: &Path, here: Option<&Path>) -> PickerItem {
    let detail = path.display().to_string();
    let detail = if here == Some(path) {
        format!("{detail} · here")
    } else {
        detail
    };
    PickerItem {
        label: vault_title(path).into(),
        detail: detail.clone().into(),
        detail_ranges: Vec::new(),
        search: detail.into(),
    }
}

/// The recent-vault list the switcher shows: most recent first, minus any
/// that have stopped being directories.
pub(crate) fn recent_vaults(cx: &App) -> Vec<PathBuf> {
    RecentVaults::load_from(&recent_store(cx))
        .recent
        .into_iter()
        .filter(|p| p.is_dir())
        .collect()
}

/// Every vault this process has a window for. The tests count these; the
/// switcher marks the current vault from the window's own root instead.
#[cfg(test)]
pub(crate) fn open_vaults(cx: &App) -> Vec<PathBuf> {
    cx.global::<VaultWindows>()
        .windows
        .keys()
        .cloned()
        .collect()
}

/// The window's half: the switcher's picker, and the two ways an answer is
/// carried out.
impl Workspace {
    /// `:vault` and the palette: the vaults this app remembers, most recent
    /// first, under a row that reaches the file dialog. The vault on screen
    /// is marked `here` — choosing it just focuses this window.
    pub(crate) fn change_vault(
        &mut self,
        _: &ChangeVault,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let here = self
            .vault_root()
            .canonicalize()
            .unwrap_or_else(|_| self.vault_root().to_path_buf());
        let mut rows: Vec<(PickerItem, PickerTarget)> = vec![(
            PickerItem {
                label: "Open a folder…".into(),
                detail: "a vault this app has never seen".into(),
                detail_ranges: Vec::new(),
                search: "other new folder prompt dialog".into(),
            },
            PickerTarget::VaultPrompt,
        )];
        for path in recent_vaults(cx) {
            rows.push((vault_item(&path, Some(&here)), PickerTarget::Vault(path)));
        }
        self.open_picker("Switch vault", rows, window, cx);
    }

    /// A named vault: open its window. The asking window stays open — the
    /// user closes it if they want it gone — which is also what keeps the
    /// keyboard honest: gpui's key-repeat timer follows focus, and closing
    /// the window under a half-finished keystroke hands that keystroke's
    /// repeats to the new window.
    pub(crate) fn switch_vault(
        &mut self,
        path: &std::path::Path,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Err(e) = open_vault_window(path, OpenOptions::default(), cx) {
            self.say(format!("{e:#}"), cx);
            cx.notify();
        }
    }

    /// The file dialog's answer opens the chosen folder in a window here;
    /// the window that asked steps aside once the new one is up.
    pub(crate) fn prompt_for_vault(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        let rx = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Open a vault".into()),
        });
        cx.spawn(async move |ws, cx| {
            let paths = match rx.await {
                Ok(Ok(Some(paths))) => paths,
                // Cancelled, or a desktop without a working portal: the
                // picker already closed, and the status bar said nothing,
                // so silence is the honest answer.
                _ => return,
            };
            let Some(path) = paths.into_iter().next() else {
                return;
            };
            // The asking window stays: the new vault opens beside it, and
            // closing the old one is the user's call, not this flow's.
            if let Err(e) = cx.update(|cx| open_vault_window(&path, OpenOptions::default(), cx)) {
                let _ = ws.update(cx, |ws, cx| ws.say(format!("{e:#}"), cx));
            }
        })
        .detach();
    }

    /// `:new-window`: another window on this vault. The vault's services are
    /// reused, so the index, the watcher walk and the MCP channel stay single
    /// however many windows look at the vault; the tabs, tree and editor are
    /// each window's own.
    pub(crate) fn new_window(
        &mut self,
        _: &NewWindow,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match open_extra_window(self.vault_root(), cx) {
            Ok(_opened) => self.say("new window", cx),
            Err(e) => self.say(format!("{e:#}"), cx),
        }
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A claim written on another machine has to say which one, and say what
    /// the user can actually do about it: nothing closed here frees the vault.
    #[cfg(any(unix, windows))]
    #[test]
    fn a_claim_from_another_machine_names_that_machine() {
        let here = host_name().expect("the tests run on a named machine");
        let said = claim_refusal(&Holder {
            pid: Some(82976),
            host: Some(format!("{here}-elsewhere")),
        });
        assert!(
            said.contains(&format!("pid 82976 on {here}-elsewhere")),
            "the pid is useless without the machine it lives on: {said}"
        );
        assert!(
            said.contains("another machine") && said.contains(".shale/"),
            "the fix is on the other machine or in the sync, and the message says so: {said}"
        );
    }

    /// The ordinary case — a second Shale on this machine — keeps the old
    /// advice and does not send the user off to a machine that does not exist.
    #[cfg(any(unix, windows))]
    #[test]
    fn a_claim_from_this_machine_says_here_and_closes_here() {
        let here = host_name().expect("the tests run on a named machine");
        let said = claim_refusal(&Holder {
            pid: Some(4242),
            host: Some(here),
        });
        assert!(
            said.contains("pid 4242 here"),
            "same machine, one word: {said}"
        );
        assert!(
            said.contains("close that one first") && !said.contains("another machine"),
            "the window to close is on this machine: {said}"
        );
    }

    /// A claim file written by an older Shale carries only a pid. It still
    /// refuses, still names the pid, and invents no machine.
    #[cfg(any(unix, windows))]
    #[test]
    fn an_older_claim_file_with_only_a_pid_still_reads() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("lock");
        std::fs::write(&path, "82976\n")?;
        let holder = read_holder(&path);
        assert_eq!(holder.pid, Some(82976));
        assert_eq!(holder.host, None, "no line two, no machine invented");
        let said = claim_refusal(&holder);
        assert!(said.contains("(pid 82976)"), "the pid survives: {said}");
        assert!(
            said.contains("close that one first"),
            "with no machine named, this machine is assumed: {said}"
        );

        // An empty or unreadable file is still a held claim: the refusal has to
        // be sayable, and it must not invent a holder.
        std::fs::write(&path, "")?;
        let holder = read_holder(&path);
        assert_eq!(holder, Holder::default());
        assert!(
            claim_refusal(&holder).contains("another Shale"),
            "an unlabelled claim is still a claim"
        );
        assert_eq!(read_holder(&dir.path().join("absent")), Holder::default());
        Ok(())
    }

    /// The label is rewritten exactly, not merely appended: a shorter new label
    /// must not leave a longer previous label's tail behind, or the machine
    /// read back is a word from the old one.
    #[cfg(any(unix, windows))]
    #[test]
    fn a_rewritten_claim_label_leaves_no_tail() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("lock");
        std::fs::write(&path, "99999\nA-VERY-LONG-MACHINE-NAME-0001\n")?;
        let mut file = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(&path)?;
        write_claim(&mut file);
        let holder = read_holder(&path);
        assert_eq!(holder.pid, Some(std::process::id()));
        assert_eq!(holder.host.as_deref(), host_name().as_deref());
        Ok(())
    }

    /// The label has to survive the claim being held — that is the whole reason
    /// the lock sits past it. A Windows byte-range lock fails any read whose
    /// buffer reaches into the locked span, so this pins both halves: the lock
    /// really is where it says it is, and the capped read still gets the holder.
    /// A refusal that cannot read the label is a refusal that names nobody.
    #[cfg(windows)]
    #[test]
    fn the_label_is_readable_while_the_claim_is_held() -> Result<()> {
        use std::io::Read as _;
        use std::os::windows::fs::OpenOptionsExt;
        use std::os::windows::io::AsRawHandle;
        use windows_sys::Win32::Foundation::HANDLE;
        use windows_sys::Win32::Storage::FileSystem::{
            FILE_SHARE_READ, FILE_SHARE_WRITE, LOCKFILE_EXCLUSIVE_LOCK, LOCKFILE_FAIL_IMMEDIATELY,
            LockFileEx,
        };
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("lock");
        let holder = std::fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
            .open(&path)?;
        let mut ov = claim_overlap();
        assert_ne!(
            unsafe {
                LockFileEx(
                    holder.as_raw_handle() as HANDLE,
                    LOCKFILE_EXCLUSIVE_LOCK | LOCKFILE_FAIL_IMMEDIATELY,
                    0,
                    CLAIM_LOCK_LEN,
                    0,
                    &mut ov,
                )
            },
            0,
            "the test holds the claim now"
        );

        let mut holder = holder;
        write_claim(&mut holder);
        assert_eq!(
            read_holder(&path).pid,
            Some(std::process::id()),
            "the pid reads back while the claim is held"
        );
        assert_eq!(
            read_holder(&path).host,
            host_name(),
            "and so does the machine"
        );

        // Not a vacuous test: an uncapped read does reach the locked span and
        // does fail, which is the failure the capped read above avoids.
        let wide = std::fs::File::open(&path).and_then(|mut file| {
            let mut buf = vec![0u8; 8192];
            file.read(&mut buf)
        });
        assert!(
            wide.is_err(),
            "a read that reaches into the locked span has to fail, or the lock is not where the claim says it is"
        );
        Ok(())
    }
}
