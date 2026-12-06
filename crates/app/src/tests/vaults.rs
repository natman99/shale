//! One Shale, one window per vault: the registry that opens vault windows,
//! the claim that keeps other processes out, and the recent list the switcher
//! reads.

use shale_core::RecentVaults;

use super::*;
use crate::tests::review::{command_line, say};
use crate::workspace::vaults::{self, OpenOptions};

/// A vault directory with one note in it, literally named `name` — the
/// switcher's rows are named for the directory, so a test that types a vault's
/// name has to have a vault whose name is in the path. Returns the temp dir
/// that owns the tree and the vault path inside it.
pub(crate) fn vault_dir(name: &str) -> (tempfile::TempDir, std::path::PathBuf) {
    let base = tempfile::tempdir().unwrap();
    let dir = base.path().join(name);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("a.md"), format!("# {name}\n")).unwrap();
    // These tests pump the scheduler long enough for a live `harper-ls` to
    // answer, and its reader thread waking the foreground executor trips the
    // test scheduler's determinism check. The checker is off here.
    std::fs::create_dir_all(dir.join(".shale")).unwrap();
    std::fs::write(
        dir.join(".shale").join("config.toml"),
        "[spellcheck]\nenabled = false\n",
    )
    .unwrap();
    (base, dir)
}

/// The globals a vault-opening run needs, with the recent store pointed at
/// the temp dir so the test does not edit anyone's real memory.
fn setup(cx: &mut TestAppContext, store: &std::path::Path) {
    cx.update(|cx| {
        cx.bind_keys(keybindings());
        cx.set_global(vaults::VaultWindows::new());
        cx.set_global(vaults::RecentStore(store.to_path_buf()));
    });
}

/// The way in is lenient: a config this Shale does not fully understand —
/// a section from a newer Shale, or a stray edit — opens the vault anyway,
/// and the window says on the status line what it left unread.
#[gpui::test]
fn a_vault_with_an_unknown_config_section_still_opens(cx: &mut TestAppContext) {
    let store = tempfile::tempdir().unwrap();
    setup(cx, &store.path().join("recent.json"));
    let (_k, dir) = vault_dir("alpha");
    std::fs::write(
        dir.join(".shale").join("config.toml"),
        "[spellcheck]\nenabled = false\n\n[frobnicate]\ncadence = 3\n",
    )
    .unwrap();

    let w = cx
        .update(|cx| vaults::open_vault_window(&dir, OpenOptions::default(), cx))
        .expect("the unknown section does not bar the vault");
    let mut vcx = VisualTestContext::from_window(w.into(), cx);
    let status = w.update(&mut vcx, |ws, _w, _cx| ws.status()).unwrap();
    assert!(
        status.contains("[frobnicate]"),
        "the status line names what was ignored: {status:?}"
    );
}

#[gpui::test]
fn two_vaults_are_two_windows_in_one_process(cx: &mut TestAppContext) {
    let store = tempfile::tempdir().unwrap();
    setup(cx, &store.path().join("recent.json"));
    let (_ka, a) = vault_dir("alpha");
    let (_kb, b) = vault_dir("beta");

    let wa = cx
        .update(|cx| vaults::open_vault_window(&a, OpenOptions::default(), cx))
        .unwrap();
    let wb = cx
        .update(|cx| vaults::open_vault_window(&b, OpenOptions::default(), cx))
        .unwrap();
    assert_ne!(wa.window_id(), wb.window_id(), "two vaults, two windows");
    let mut opened = cx.update(|cx| vaults::open_vaults(cx));
    opened.sort();
    let mut want = vec![a.canonicalize().unwrap(), b.canonicalize().unwrap()];
    want.sort();
    assert_eq!(opened, want);
}

#[gpui::test]
fn the_same_vault_focuses_its_window_instead_of_opening_a_second(cx: &mut TestAppContext) {
    let store = tempfile::tempdir().unwrap();
    setup(cx, &store.path().join("recent.json"));
    let (_ka, a) = vault_dir("alpha");

    let first = cx
        .update(|cx| vaults::open_vault_window(&a, OpenOptions::default(), cx))
        .unwrap();
    // The same vault spelled through a `.` — the registry canonicalizes.
    let spelled = a.join(".").join("a.md").parent().unwrap().to_path_buf();
    let again = cx
        .update(|cx| vaults::open_vault_window(&spelled, OpenOptions::default(), cx))
        .unwrap();
    assert_eq!(
        first.window_id(),
        again.window_id(),
        "one vault, one window, whatever the spelling"
    );
    assert_eq!(cx.update(|cx| vaults::open_vaults(cx)).len(), 1);
}

/// A normal (no-argument) start claims the vault under the recent list's
/// displayable spelling and seeds that claim into the registry; every later
/// lookup goes by the canonical spelling — on Windows, the same folder with
/// the verbatim `\\?\` prefix grown back. A seed that misses its own claim
/// makes the next `claim_vault` collide with this process's own handle, and
/// the vault is refused with a message naming the very pid that holds it:
/// that was the bug where a normal Windows start always fell to the vault
/// picker, and every row on the picker refused the same way.
#[cfg(windows)]
#[gpui::test]
fn a_startup_claim_survives_the_canonical_spelling(cx: &mut TestAppContext) {
    let store = tempfile::tempdir().unwrap();
    setup(cx, &store.path().join("recent.json"));
    let (_k, dir) = vault_dir("seeded");
    // The spelling the recent list stores, and the spelling `main` claims with.
    let spelled = shale_core::recent::displayable(&dir.canonicalize().unwrap());
    let claim = vaults::claim_vault(&spelled)
        .unwrap()
        .expect("the vault is unclaimed");
    cx.update(|cx| {
        vaults::seed_claim(spelled.clone(), Some(claim), cx);
        vaults::open_vault_window(&spelled, OpenOptions::default(), cx)
    })
    .expect("the run's own claim is found, not fought with");
}

#[gpui::test]
fn opening_a_vault_records_it_for_the_next_start(cx: &mut TestAppContext) {
    let store = tempfile::tempdir().unwrap();
    let store_path = store.path().join("recent.json");
    setup(cx, &store_path);
    let (_ka, a) = vault_dir("alpha");
    let (_kb, b) = vault_dir("beta");

    cx.update(|cx| vaults::open_vault_window(&a, OpenOptions::default(), cx))
        .unwrap();
    cx.update(|cx| vaults::open_vault_window(&b, OpenOptions::default(), cx))
        .unwrap();

    let recent = RecentVaults::load_from(&store_path);
    let clean = |p: &std::path::Path| shale_core::recent::displayable(p);
    assert_eq!(
        recent.recent,
        vec![
            clean(&b.canonicalize().unwrap()),
            clean(&a.canonicalize().unwrap())
        ],
        "most recent first, spelled the way a person would write it"
    );
    assert_eq!(
        recent.last.as_deref(),
        Some(clean(&b.canonicalize().unwrap()).as_path())
    );
    assert_eq!(
        cx.update(|cx| vaults::recent_vaults(cx)),
        recent.recent,
        "and the switcher reads the same list"
    );
}

#[cfg(windows)]
#[gpui::test]
fn a_vault_claimed_elsewhere_is_refused(cx: &mut TestAppContext) {
    use std::os::windows::io::AsRawHandle;
    let store = tempfile::tempdir().unwrap();
    setup(cx, &store.path().join("recent.json"));
    let (_ka, a) = vault_dir("alpha");

    // Another process's claim: the lock file, held. `LockFileEx` is
    // process-exclusive, so holding it here is what another Shale holding it
    // looks like to the claim.
    std::fs::create_dir_all(a.join(".shale")).unwrap();
    let held = std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(a.join(".shale").join("lock"))
        .unwrap();
    let mut ov: windows_sys::Win32::System::IO::OVERLAPPED = unsafe { std::mem::zeroed() };
    let locked = unsafe {
        windows_sys::Win32::Storage::FileSystem::LockFileEx(
            held.as_raw_handle() as windows_sys::Win32::Foundation::HANDLE,
            windows_sys::Win32::Storage::FileSystem::LOCKFILE_EXCLUSIVE_LOCK
                | windows_sys::Win32::Storage::FileSystem::LOCKFILE_FAIL_IMMEDIATELY,
            0,
            1 << 20,
            0,
            &mut ov,
        )
    };
    assert_ne!(locked, 0, "the test holds the claim now");

    let err = cx
        .update(|cx| vaults::open_vault_window(&a, OpenOptions::default(), cx))
        .unwrap_err();
    assert!(
        format!("{err:#}").contains("already open"),
        "the refusal says why: {err:#}"
    );
}

#[cfg(unix)]
#[gpui::test]
fn a_vault_claimed_elsewhere_is_refused(cx: &mut TestAppContext) {
    use std::os::unix::io::AsRawFd;
    let store = tempfile::tempdir().unwrap();
    setup(cx, &store.path().join("recent.json"));
    let (_ka, a) = vault_dir("alpha");

    // Another process's claim: the lock file, held.
    std::fs::create_dir_all(a.join(".shale")).unwrap();
    let held = std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(a.join(".shale").join("lock"))
        .unwrap();
    assert_eq!(
        unsafe { libc::flock(held.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) },
        0,
        "the test holds the claim now"
    );

    let err = cx
        .update(|cx| vaults::open_vault_window(&a, OpenOptions::default(), cx))
        .unwrap_err();
    assert!(
        format!("{err:#}").contains("already open"),
        "the refusal says why: {err:#}"
    );
    assert!(cx.update(|cx| vaults::open_vaults(cx)).is_empty());
}

/// The lock file is a label as well as a lock. Whoever reads it next — a person
/// poking at a stuck vault, or the next Shale writing its refusal — should be
/// able to tell which process on which machine holds it, which is the whole
/// point once a vault can live in a folder two machines share.
#[cfg(any(unix, windows))]
#[gpui::test]
fn the_claim_labels_the_lock_file_with_pid_and_machine(cx: &mut TestAppContext) {
    let store = tempfile::tempdir().unwrap();
    setup(cx, &store.path().join("recent.json"));
    let (_ka, a) = vault_dir("alpha");

    let _w = cx
        .update(|cx| vaults::open_vault_window(&a, OpenOptions::default(), cx))
        .expect("an unclaimed vault opens");
    let label = std::fs::read_to_string(a.join(".shale").join("lock")).unwrap();
    let mut lines = label.lines().map(str::trim);
    assert_eq!(
        lines.next().and_then(|pid| pid.parse::<u32>().ok()),
        Some(std::process::id()),
        "line 1 is this process: {label:?}"
    );
    assert_eq!(
        lines.next(),
        vaults::host_name().as_deref(),
        "line 2 names the machine, so a synced vault's refusal can name it too: {label:?}"
    );
}

#[gpui::test]
fn a_closed_window_frees_its_vault(cx: &mut TestAppContext) {
    let store = tempfile::tempdir().unwrap();
    setup(cx, &store.path().join("recent.json"));
    let (_ka, a) = vault_dir("alpha");

    let window = cx
        .update(|cx| vaults::open_vault_window(&a, OpenOptions::default(), cx))
        .unwrap();
    assert_eq!(cx.update(|cx| vaults::open_vaults(cx)).len(), 1);
    cx.update(|cx| {
        window
            .update(cx, |_ws, window, _cx| window.remove_window())
            .unwrap();
    });
    // The registry notices the release, and the vault can be opened again —
    // by this process, in a fresh window.
    assert!(
        cx.update(|cx| vaults::open_vaults(cx)).is_empty(),
        "the registry forgot the closed window"
    );
    let again = cx
        .update(|cx| vaults::open_vault_window(&a, OpenOptions::default(), cx))
        .unwrap();
    assert_ne!(window.window_id(), again.window_id());
}

/// `:vault` lists what the app remembers, and choosing a row opens that vault
/// and closes the window that asked.
#[gpui::test]
fn the_vault_picker_switches_to_a_recent_vault(cx: &mut TestAppContext) {
    let store = tempfile::tempdir().unwrap();
    let store_path = store.path().join("recent.json");
    setup(cx, &store_path);
    let (_ka, a) = vault_dir("alpha");
    let (_kb, b) = vault_dir("beta");
    // Both vaults get opened, so both are remembered; beta's window then
    // closes, so the switch is a real move and not a focus.
    let wa = cx
        .update(|cx| vaults::open_vault_window(&a, OpenOptions::default(), cx))
        .unwrap();
    let wb = cx
        .update(|cx| vaults::open_vault_window(&b, OpenOptions::default(), cx))
        .unwrap();
    cx.update(|cx| {
        wb.update(cx, |_ws, window, _cx| window.remove_window())
            .unwrap()
    });
    let mut vcx = VisualTestContext::from_window(wa.into(), cx);

    vcx.simulate_keystrokes(": v a u l t enter");
    assert_eq!(
        wa.update(&mut vcx, |ws, _w, cx| ws.picker_matches(cx))
            .unwrap(),
        Some(3),
        "the folder row and both vaults"
    );

    vcx.simulate_input("beta");
    vcx.simulate_keystrokes("enter");
    // The asking window stays open — closing it is the user's call — so
    // the new vault's window simply opens beside it.
    drop(vcx);

    let mut opened = cx.update(|cx| vaults::open_vaults(cx));
    opened.sort();
    let mut both = vec![a.canonicalize().unwrap(), b.canonicalize().unwrap()];
    both.sort();
    assert_eq!(opened, both, "both vaults have windows now");
    assert!(
        wa.read_with(cx, |_ws, _cx| ()).is_ok(),
        "the window that asked stays"
    );
}

/// Picking the vault that is already on screen just keeps it: no second
/// window, and the asking window stays.
#[gpui::test]
fn picking_here_keeps_the_window(cx: &mut TestAppContext) {
    let store = tempfile::tempdir().unwrap();
    let store_path = store.path().join("recent.json");
    setup(cx, &store_path);
    let (_ka, a) = vault_dir("alpha");
    let wa = cx
        .update(|cx| vaults::open_vault_window(&a, OpenOptions::default(), cx))
        .unwrap();
    let cx = &mut VisualTestContext::from_window(wa.into(), cx);

    cx.simulate_keystrokes(": v a u l t enter");
    assert_eq!(
        wa.update(cx, |ws, _w, cx| ws.picker_matches(cx)).unwrap(),
        Some(2),
        "the folder row and the vault on screen"
    );
    cx.simulate_input("alpha");
    cx.simulate_keystrokes("enter");

    assert_eq!(cx.update(|_window, cx| vaults::open_vaults(cx)).len(), 1);
    assert!(
        wa.read_with(cx, |_ws, _cx| ()).is_ok(),
        "the window is still there"
    );
}

/// The per-window half of the session file. Two windows on one vault each
/// keep their own room — different notes, different slots — and a save from
/// one never writes over the other. Close both, reopen, and each window wakes
/// up where the window that held its slot left it.
#[gpui::test]
async fn two_windows_remember_their_own_rooms(cx: &mut TestAppContext) {
    let store = tempfile::tempdir().unwrap();
    setup(cx, &store.path().join("recent.json"));
    let (_dir, vault) = vault_dir("per_window_sessions");
    std::fs::write(vault.join("alpha.md"), "# Alpha\n").unwrap();
    std::fs::write(vault.join("beta.md"), "# Beta\n").unwrap();

    let a = cx
        .update(|cx| vaults::open_vault_window(&vault, OpenOptions::default(), cx))
        .unwrap();
    // The second window comes in the way a second window really arrives:
    // `:new-window`, sharing the vault's services.
    let b = cx
        .update(|cx| vaults::open_extra_window(&vault, cx))
        .unwrap();
    a.update(cx, |ws, _window, cx| {
        ws.open_note(&PathBuf::from("alpha.md"), cx)
    })
    .unwrap();
    b.update(cx, |ws, _window, cx| {
        ws.open_note(&PathBuf::from("beta.md"), cx)
    })
    .unwrap();
    // The windows have to be painted once before their sessions carry a
    // frame: render is where the bounds are noticed.
    for handle in [a, b] {
        let mut vcx = VisualTestContext::from_window(handle.into(), cx);
        for _ in 0..2 {
            vcx.update(|window, cx| window.draw(cx).clear(cx));
        }
    }
    a.update(cx, |ws, _window, cx| ws.save_session(cx)).unwrap();
    b.update(cx, |ws, _window, cx| ws.save_session(cx)).unwrap();

    // One file, two slots, and the frame each window sat in rides along.
    let slot_of = |w: gpui::WindowHandle<crate::workspace::Workspace>, cx: &mut TestAppContext| {
        w.update(cx, |ws, _window, _cx| ws.session_slot()).unwrap()
    };
    let (sa, sb) = (slot_of(a, cx), slot_of(b, cx));
    assert_ne!(sa, sb, "two windows, two slots");
    let sessions = shale_core::Sessions::load(&vault).unwrap();
    assert_eq!(sessions.slots.len(), sb + 1);
    assert_eq!(
        sessions.slots[sa].tabs[0].path,
        Some(PathBuf::from("alpha.md"))
    );
    assert_eq!(
        sessions.slots[sb].tabs[0].path,
        Some(PathBuf::from("beta.md"))
    );
    let geom = sessions.slots[sa].window.clone().expect("a frame is saved");
    assert_eq!((geom.w, geom.h), (1200., 800.));

    // Close both, reopen: slot 0 remembers alpha, slot 1 remembers beta.
    a.update(cx, |_ws, window, _cx| window.remove_window())
        .unwrap();
    b.update(cx, |_ws, window, _cx| window.remove_window())
        .unwrap();
    let a2 = cx
        .update(|cx| vaults::open_vault_window(&vault, OpenOptions::default(), cx))
        .unwrap();
    let b2 = cx
        .update(|cx| vaults::open_extra_window(&vault, cx))
        .unwrap();
    let room = |w: gpui::WindowHandle<crate::workspace::Workspace>, cx: &mut TestAppContext| {
        w.update(cx, |ws, _window, _cx| {
            ws.pane()
                .tabs
                .iter()
                .map(|t| t.path().map(|p| p.to_path_buf()))
                .collect::<Vec<_>>()
        })
        .unwrap()
    };
    assert_eq!(room(a2, cx), vec![Some(PathBuf::from("alpha.md"))]);
    assert_eq!(room(b2, cx), vec![Some(PathBuf::from("beta.md"))]);
}

/// Two windows on one vault: two frames, one set of services. The claim
/// stays single, the watcher walks once, the MCP channel answers once —
/// which is the whole reason a second *window* is allowed where a second
/// *process* is refused.
#[gpui::test]
fn two_windows_on_one_vault_share_one_services(cx: &mut TestAppContext) {
    let store = tempfile::tempdir().unwrap();
    let store_path = store.path().join("recent.json");
    setup(cx, &store_path);
    let (_ka, a) = vault_dir("alpha");
    let root = a.canonicalize().unwrap();

    let w1 = cx
        .update(|cx| vaults::open_vault_window(&a, OpenOptions::default(), cx))
        .unwrap();
    let w2 = cx.update(|cx| vaults::open_extra_window(&a, cx)).unwrap();
    assert_ne!(w1.window_id(), w2.window_id(), "two frames");
    let (wins, services) = cx.read(|cx| {
        let g = cx.global::<vaults::VaultWindows>();
        (g.window_count(&root), g.services_up(&root))
    });
    assert_eq!(
        (wins, services),
        (2, true),
        "one vault, one set of services"
    );

    // Closing one leaves the other fully alive: the services and the claim
    // go only with the last window.
    cx.update(|cx| {
        w1.update(cx, |_ws, window, _| window.remove_window())
            .unwrap()
    });
    let (wins, services) = cx.read(|cx| {
        let g = cx.global::<vaults::VaultWindows>();
        (g.window_count(&root), g.services_up(&root))
    });
    assert_eq!(
        (wins, services),
        (1, true),
        "the survivor keeps the vault open"
    );
    w2.read_with(cx, |_ws, _cx| ()).unwrap();

    // And the last one out takes the claim with it: the vault opens fresh.
    cx.update(|cx| {
        w2.update(cx, |_ws, window, _| window.remove_window())
            .unwrap()
    });
    let (wins, services) = cx.read(|cx| {
        let g = cx.global::<vaults::VaultWindows>();
        (g.window_count(&root), g.services_up(&root))
    });
    assert_eq!((wins, services), (0, false), "the vault is fully released");
    let w3 = cx
        .update(|cx| vaults::open_vault_window(&a, OpenOptions::default(), cx))
        .unwrap();
    w3.read_with(cx, |_ws, _cx| ()).unwrap();
}

/// The whole-run commands ask the registry about every window in the run, and the
/// window that asked is one of them. gpui refuses to *read* a window that is already
/// on the stack, and `:wall` runs inside the asking window's own update — so a
/// registry that knows that window (every real window does; a test built without the
/// registry does not) turns `:wall` into the panic
/// "attempted to read a window that is already on the stack".
#[gpui::test]
fn wall_writes_every_window_including_the_one_that_asked(cx: &mut TestAppContext) {
    let store = tempfile::tempdir().unwrap();
    setup(cx, &store.path().join("recent.json"));
    let (_dir, vault) = vault_dir("wall_where_the_registry_knows");
    std::fs::write(vault.join("b.md"), "# Bee\n").unwrap();
    let a = cx
        .update(|cx| vaults::open_vault_window(&vault, OpenOptions::default(), cx))
        .unwrap();
    let b = cx
        .update(|cx| vaults::open_extra_window(&vault, cx))
        .unwrap();
    a.update(cx, |ws, _window, cx| {
        ws.open_note(&PathBuf::from("a.md"), cx)
    })
    .unwrap();
    b.update(cx, |ws, _window, cx| {
        ws.open_note(&PathBuf::from("b.md"), cx)
    })
    .unwrap();
    let mut va = VisualTestContext::from_window(a.into(), cx);
    let mut vb = VisualTestContext::from_window(b.into(), cx);
    for vcx in [&mut va, &mut vb] {
        for _ in 0..2 {
            vcx.update(|window, cx| window.draw(cx).clear(cx));
        }
    }
    // One note ahead of its file in each window: the asking one and the other.
    vb.simulate_keystrokes("A");
    vb.simulate_input(" edited there");
    va.simulate_keystrokes("A");
    va.simulate_input(" edited here");
    command_line("wall", &mut va);
    assert_eq!(
        std::fs::read_to_string(vault.join("a.md")).unwrap(),
        "# wall_where_the_registry_knows edited here\n",
        "the asking window's note is written like any other window's"
    );
    assert_eq!(
        std::fs::read_to_string(vault.join("b.md")).unwrap(),
        "# Bee edited there\n",
        "and so is the other window's"
    );
    assert_eq!(
        say(&a, &mut va),
        "wrote 2 notes",
        "and the count is the whole run's, not the asking window's"
    );
}

/// `:qall` from a window the registry knows: every window leaves by its own door, the
/// one that asked included. Reaching into that window from inside its own update is
/// refused by gpui — a read panics, an update is dropped without running — so the
/// asking window stayed open while the others went.
#[gpui::test]
fn qall_closes_the_window_that_asked(cx: &mut TestAppContext) {
    let store = tempfile::tempdir().unwrap();
    setup(cx, &store.path().join("recent.json"));
    let (_dir, vault) = vault_dir("qall_where_the_registry_knows");
    let a = cx
        .update(|cx| vaults::open_vault_window(&vault, OpenOptions::default(), cx))
        .unwrap();
    let b = cx
        .update(|cx| vaults::open_extra_window(&vault, cx))
        .unwrap();
    let mut vcx = VisualTestContext::from_window(a.into(), cx);
    for _ in 0..2 {
        vcx.update(|window, cx| window.draw(cx).clear(cx));
    }
    command_line("qall", &mut vcx);
    cx.run_until_parked();
    let left = cx.update(|cx| {
        let g = cx.global::<vaults::VaultWindows>();
        g.window_count(&vault)
    });
    assert_eq!(
        left, 0,
        "both windows left the run, the asking one included"
    );
    let _ = b;
}

/// The whole run is asked, not only the window under the keyboard: a note ahead of its
/// file in ANOTHER window stops this window's `:qall` and names itself.
#[gpui::test]
fn qall_refuses_for_a_dirty_note_in_another_window(cx: &mut TestAppContext) {
    let store = tempfile::tempdir().unwrap();
    setup(cx, &store.path().join("recent.json"));
    let (_dir, vault) = vault_dir("qall_across_two_windows");
    std::fs::write(vault.join("b.md"), "# Bee\n").unwrap();
    let a = cx
        .update(|cx| vaults::open_vault_window(&vault, OpenOptions::default(), cx))
        .unwrap();
    let b = cx
        .update(|cx| vaults::open_extra_window(&vault, cx))
        .unwrap();
    a.update(cx, |ws, _window, cx| {
        ws.open_note(&PathBuf::from("a.md"), cx)
    })
    .unwrap();
    b.update(cx, |ws, _window, cx| {
        ws.open_note(&PathBuf::from("b.md"), cx)
    })
    .unwrap();
    let mut va = VisualTestContext::from_window(a.into(), cx);
    let mut vb = VisualTestContext::from_window(b.into(), cx);
    for vcx in [&mut va, &mut vb] {
        for _ in 0..2 {
            vcx.update(|window, cx| window.draw(cx).clear(cx));
        }
    }
    vb.simulate_keystrokes("A");
    vb.simulate_input(" unsaved there");
    command_line("qall", &mut va);
    assert_eq!(
        std::fs::read_to_string(vault.join("b.md")).unwrap(),
        "# Bee\n",
        "nothing was written"
    );
    let said = say(&a, &mut va);
    assert!(
        said.contains("b.md"),
        "the refusal names the note in the other window: {said}"
    );
}

/// A scratch vault recorded in a person's real recent list is a ghost: the next
/// start names it as the last vault and fails to the picker when it turns out
/// to be gone. The store redirect is the guard — a test that opens a vault
/// window without setting `RecentStore` must land on a per-run temp file, never
/// on the real `~/.local/state/shale/` store.
#[gpui::test]
fn the_test_binary_keeps_its_recent_vaults_to_itself(cx: &mut TestAppContext) {
    let store = cx.update(|cx| vaults::recent_store(cx));
    assert!(
        store.starts_with(std::env::temp_dir())
            && store.to_string_lossy().contains("shale-recent-test"),
        "the default store in the test binary is a temp file, not the real one: {}",
        store.display()
    );
}
