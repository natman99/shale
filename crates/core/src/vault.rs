use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};

use anyhow::{Context, Result, bail};

use crate::watch::Stamp;

/// Directories that should never be treated as vault content.
const IGNORED_DIRS: &[&str] = &[".git", ".obsidian", ".trash", ".shale"];

/// Characters Obsidian refuses in a file or folder name. Keeping them out of the
/// names Shale creates is what makes a vault stay openable in Obsidian.
const FORBIDDEN_NAME_CHARS: &[char] = &['*', '"', '\\', '/', '<', '>', ':', '|', '?'];

/// A markdown note inside a vault, addressed by a vault-relative path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VaultEntry {
    /// Vault-relative path, e.g. `notes/idea.md`. Written out with [`rel_text`], which is what
    /// makes the same note one string on every platform.
    pub path: PathBuf,
}

impl VaultEntry {
    /// Display name without extension, e.g. `idea`.
    pub fn stem(&self) -> &str {
        self.path.file_stem().and_then(|s| s.to_str()).unwrap_or("")
    }
}

/// The one text form of a vault-relative path: `/`-joined, on every platform.
///
/// A `PathBuf` renders with `\` on Windows, and a vault-relative path is not only a path — it is
/// a graph node's label, a `folder:` filter's prefix, an index row's key, and text a user reads
/// in a status line. Every one of those is written by hand with `/`, in a note, a config file or
/// a query, so the platform's rendering makes them disagree with the note on disk. Everything
/// that turns a relative path into text goes through here.
///
/// Going through `components()` rather than replacing separators also drops `.` and doubled
/// separators, which is what makes a path written two ways compare as one path.
pub fn rel_text(rel: impl AsRef<Path>) -> String {
    rel.as_ref()
        .components()
        .map(|comp| comp.as_os_str().to_string_lossy())
        .collect::<Vec<_>>()
        .join("/")
}

/// The other direction: text a user typed into a vault-relative path.
///
/// A typed path is always spelled with `/` — at the `:` line, in a prompt, in
/// a wiki-link — but `PathBuf::from` only reads `/` as a separator on unix. On
/// Windows the whole string arrives as *one* component, and `inbox/Thought.md`
/// becomes a single name with a slash inside it: a name Windows refuses, so
/// the note is never created. Splitting on `/` here is what makes a typed path
/// mean the same folders on every platform.
///
/// A typed `\` is refused on every platform, the same refusal
/// [`checked_rel`] makes: on Windows `components` would silently turn it into
/// a folder, and a name holding one cannot live in a portable vault.
pub fn rel_from_text(text: &str) -> Result<PathBuf> {
    if text.contains('\\') {
        bail!("`\\` is not allowed in a note name ({text})");
    }
    Ok(text
        .split('/')
        .filter(|part| !part.is_empty())
        .fold(PathBuf::new(), |mut path, part| {
            path.push(part);
            path
        }))
}

/// Pre-built lookup tables for link resolution: the same rules as
/// [`Vault::resolve_link`] and [`Vault::resolve_attachment`], but paying
/// the O(entries) build **once** instead of scanning the whole entry list
/// per link. The Vault methods delegate here, so the rules live in exactly
/// one place. Batch callers — the graph index resolves ~20k links per
/// build, and the old per-link scan froze the UI for 18 seconds on a 5k
/// vault — build one resolver over their entry slice and resolve in O(1).
#[derive(Debug, Clone)]
pub struct LinkResolver {
    /// The entries the tables index, held **once**.
    ///
    /// Each table used to hold a cloned `VaultEntry` as its value, so a resolver over N
    /// entries kept four copies of every path plus the caller's own slice — and the graph
    /// index builds two resolvers per pass, which is eight copies of every note's `PathBuf`
    /// and eight heap allocations to go with them. A table value is now a `u32` index into
    /// this vector: four bytes, no allocation.
    entries: Vec<VaultEntry>,
    /// Exact vault-relative path -> entry index (`resolve_link` step 1,
    /// `resolve_attachment` step 1's exact half).
    exact: HashMap<PathBuf, u32>,
    /// Lowercased stem -> entry index, shortest path winning a tie and the
    /// first entry in scan order winning an exact tie — `resolve_link`
    /// step 2.
    by_stem: HashMap<String, u32>,
    /// Lowercased full relative path (backslashes normalized) -> entry index —
    /// `resolve_attachment` step 1's case-insensitive half.
    by_lower_path: HashMap<String, u32>,
    /// Lowercased file name **and** lowercased stem -> entry index, shortest
    /// path winning a tie — `resolve_attachment` step 2. Entries whose
    /// file name is not valid UTF-8 are skipped; the old scan bailed out
    /// of the whole resolution on one, which this table does not.
    by_name: HashMap<String, u32>,
    /// Lowercased alias -> entry index: the **fourth** rule, and empty unless a
    /// caller hands the vault's aliases to [`LinkResolver::with_aliases`].
    ///
    /// It is consulted only after the three file rules have found nothing, which is
    /// the ruling that makes alias-awareness safe: a note actually called `anon.md`
    /// keeps `[[anon]]` even when another note lists `anon` among its aliases, so
    /// adding an alias can connect a link but can never steal one. Aliases are never
    /// consulted for attachments — an image is not aliased.
    by_alias: HashMap<String, u32>,
}

impl LinkResolver {
    /// Build the tables over `entries` — O(entries), once.
    pub fn new(entries: &[VaultEntry]) -> Self {
        let owned = entries.to_vec();
        let mut exact = HashMap::with_capacity(entries.len());
        let mut by_stem = HashMap::with_capacity(entries.len());
        let mut by_lower_path = HashMap::with_capacity(entries.len());
        let mut by_name = HashMap::with_capacity(entries.len());
        for (index, entry) in owned.iter().enumerate() {
            // A vault with four billion notes is not a thing this editor will see, and
            // the index is four bytes rather than eight where it is read four times per
            // entry.
            let index = index as u32;
            exact.insert(entry.path.clone(), index);
            // The key is built the way the query is (`rel_text`, then lowercased), or a
            // case-insensitive path match misses on any platform whose separator is not `/`.
            insert_shortest(
                &mut by_lower_path,
                rel_text(&entry.path).to_lowercase(),
                index,
                &owned,
            );
            let key = entry.stem().to_lowercase();
            insert_shortest(&mut by_stem, key, index, &owned);
            if let Some(name) = entry.path.file_name().and_then(|s| s.to_str()) {
                insert_shortest(&mut by_name, name.to_lowercase(), index, &owned);
            }
            // The old scan matched file name *or* stem; both keys live in
            // this one table, shortest-path-wins.
            insert_shortest(&mut by_name, entry.stem().to_lowercase(), index, &owned);
        }
        Self {
            entries: owned,
            exact,
            by_stem,
            by_lower_path,
            by_name,
            by_alias: HashMap::new(),
        }
    }

    /// Teach the resolver the aliases the vault declares, as
    /// `(alias, vault-relative path of the note that declares it)` pairs — which is
    /// what the `props` table already holds under the `aliases` key, so there is one
    /// source for them rather than a second table to keep in step.
    ///
    /// Two rules the caller does not have to think about: an alias whose owner is not
    /// among the entries is skipped (a name declared by a note that is not there is
    /// not a name anything can be found by), and two notes claiming one alias are
    /// settled the way the stem table settles a tie — shortest path, then scan order
    /// — so the answer is stable across passes instead of depending on which row
    /// SQLite happened to read last.
    #[must_use]
    pub fn with_aliases(mut self, aliases: &[(String, String)]) -> Self {
        for (alias, owner) in aliases {
            let key = alias.trim().to_lowercase();
            if key.is_empty() {
                continue;
            }
            let owner = PathBuf::from(owner);
            let index = match self.exact.get(&owner) {
                Some(&index) => index,
                None => match self.by_stem.get(&rel_text(&owner).to_lowercase()) {
                    Some(&index) => index,
                    None => continue,
                },
            };
            insert_shortest(&mut self.by_alias, key, index, &self.entries);
        }
        self
    }

    /// The entry a table's index points at.
    fn entry(&self, index: u32) -> &VaultEntry {
        &self.entries[index as usize]
    }

    /// The entry a note link target refers to, with the same rules as
    /// [`Vault::resolve_link`]: exact path (or `.md` appended), then
    /// case-insensitive stem with the shortest path winning.
    pub fn resolve_link(&self, target: &str) -> Option<&VaultEntry> {
        self.resolve_link_ruled(target).map(|(entry, _)| entry)
    }

    /// As [`resolve_link`](Self::resolve_link), and says **which rule** answered it.
    ///
    /// The rule is the only way a caller can tell that the name on screen is not the
    /// name of the note: a surface that shows the reader where a link goes can ask that
    /// question (the hover card's `links.hover_aliased` setting does), and comparing the
    /// target text with the resolved file name would guess — a link written as a path,
    /// or a stem that matches case-insensitively, would look aliased when it is not.
    #[must_use]
    pub fn resolve_link_ruled(&self, target: &str) -> Option<(&VaultEntry, Rule)> {
        let target = target.trim();
        if target.is_empty() {
            return None;
        }
        let as_path = PathBuf::from(target);
        if let Some(&index) = self.exact.get(&as_path) {
            return Some((self.entry(index), Rule::File));
        }
        if let Some(&index) = self.exact.get(&as_path.with_extension("md")) {
            return Some((self.entry(index), Rule::File));
        }
        if let Some(&index) = self.by_stem.get(&target.to_lowercase()) {
            return Some((self.entry(index), Rule::File));
        }
        self.by_alias
            .get(&target.to_lowercase())
            .map(|&index| (self.entry(index), Rule::Alias))
    }

    /// The entry an embed target refers to, with the same rules as
    /// [`Vault::resolve_attachment`]: exact path, case-insensitive path,
    /// then case-insensitive file name or stem, shortest path winning.
    pub fn resolve_attachment(&self, target: &str) -> Option<&VaultEntry> {
        let target = target.trim();
        if target.is_empty() {
            return None;
        }
        if let Some(&index) = self.exact.get(&PathBuf::from(target)) {
            return Some(self.entry(index));
        }
        let lower_path = target.to_lowercase().replace('\\', "/");
        if let Some(&index) = self.by_lower_path.get(&lower_path) {
            return Some(self.entry(index));
        }
        self.by_name
            .get(&target.to_lowercase())
            .map(|&index| self.entry(index))
    }
}

/// Which rule answered a link target — see [`LinkResolver::resolve_link_ruled`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rule {
    /// One of the three file rules. The name the reader sees is the note's own name.
    File,
    /// The `aliases:` property. The name the reader sees is **not** the note's name,
    /// which is the one case where a link's shown text and its target differ for
    /// reasons other than what the author typed between `[[` and `|`.
    Alias,
}

/// Insert `index` under `key`, keeping the shortest path; an exact tie
/// goes to whoever was seen first (scan order), matching the old scans.
/// The entries are passed in because the comparison is between the two
/// candidates' paths, which live in the caller's list rather than in the
/// map.
fn insert_shortest(
    map: &mut HashMap<String, u32>,
    key: String,
    index: u32,
    entries: &[VaultEntry],
) {
    let challenger = entries[index as usize].path.components().count();
    match map.get(&key) {
        Some(&current) if entries[current as usize].path.components().count() <= challenger => {}
        _ => {
            map.insert(key, index);
        }
    }
}

/// An Obsidian-compatible vault rooted at a directory on disk.
#[derive(Debug, Clone)]
pub struct Vault {
    root: PathBuf,
}

impl Vault {
    /// Open the vault rooted at `root`.
    pub fn open(root: impl AsRef<Path>) -> Result<Self> {
        let root = root.as_ref();
        if !root.is_dir() {
            bail!("vault root is not a directory: {}", root.display());
        }
        let root = root
            .canonicalize()
            .with_context(|| format!("canonicalizing vault root {}", root.display()))?;
        Ok(Self { root })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Resolve a vault-relative path to an absolute path, rejecting any
    /// path that escapes the vault root.
    pub fn resolve(&self, rel: impl AsRef<Path>) -> Result<PathBuf> {
        let rel = rel.as_ref();
        if rel.is_absolute() {
            bail!("absolute paths are not allowed: {}", rel.display());
        }
        let mut joined = self.root.clone();
        for comp in rel.components() {
            match comp {
                Component::Normal(c) => joined.push(c),
                Component::ParentDir | Component::CurDir => {
                    bail!("path traversal is not allowed: {}", rel.display());
                }
                _ => bail!("invalid path component in: {}", rel.display()),
            }
        }
        Ok(joined)
    }

    /// Convert an absolute path inside the vault to a vault-relative path.
    pub fn relativize(&self, abs: impl AsRef<Path>) -> Result<PathBuf> {
        let abs = abs.as_ref();
        abs.strip_prefix(&self.root)
            .map(Path::to_path_buf)
            .with_context(|| {
                format!(
                    "path {} is outside vault root {}",
                    abs.display(),
                    self.root.display()
                )
            })
    }

    /// All markdown (`.md`) files in the vault, sorted by relative path.
    /// Hidden directories (dot-prefixed) and known non-content directories
    /// are skipped.
    pub fn list_markdown(&self) -> Result<Vec<VaultEntry>> {
        self.walk(|name| name.ends_with(".md"))
    }

    /// Every file in the vault that is not a markdown note and not a query note —
    /// images and other attachments — sorted by relative path, with the same
    /// directories skipped as for notes.
    ///
    /// A `.shq` is excluded rather than listed, because an attachment is something an
    /// embed can *show*: leaving a query note in this list would let `![[my-query]]`
    /// resolve to it and then paint it as a broken image. Left out, the embed is a
    /// ghost until P4.3's query-embed branch lands, which is the honest answer.
    pub fn list_attachments(&self) -> Result<Vec<VaultEntry>> {
        self.walk(|name| !name.ends_with(".md") && !name.ends_with(".shq"))
    }

    /// Every query note in the vault (`.shq`), sorted by relative path. These are not
    /// notes and not attachments: they are saved questions, and the surfaces that list
    /// them — the query picker, the embed resolver's third branch — read this list
    /// rather than filtering the attachment list, so "is this a query?" is one answer.
    pub fn list_queries(&self) -> Result<Vec<VaultEntry>> {
        self.walk(|name| name.ends_with(".shq"))
    }

    /// Every directory in the vault, sorted by relative path, with the same
    /// directories skipped as for notes. The file tree needs these because a
    /// folder that holds no notes yet is still a folder the user can see and
    /// open.
    pub fn list_dirs(&self) -> Result<Vec<VaultEntry>> {
        let mut out = Vec::new();
        let mut stack = vec![self.root.clone()];
        while let Some(dir) = stack.pop() {
            let read = match fs::read_dir(&dir) {
                Ok(read) => read,
                Err(err) if err.kind() == io::ErrorKind::NotFound => continue,
                Err(err) => {
                    return Err(err).with_context(|| format!("reading dir {}", dir.display()));
                }
            };
            for entry in read {
                let entry =
                    entry.with_context(|| format!("reading dir entry in {}", dir.display()))?;
                let name = entry.file_name();
                let name = name.to_string_lossy();
                if name.starts_with('.') || IGNORED_DIRS.contains(&name.as_ref()) {
                    continue;
                }
                let path = entry.path();
                if entry.file_type()?.is_dir() {
                    out.push(VaultEntry {
                        path: self.relativize(&path)?,
                    });
                    stack.push(path);
                }
            }
        }
        out.sort_by(|a, b| a.path.cmp(&b.path));
        Ok(out)
    }

    /// Every file and directory in the vault, keyed by vault-relative path and
    /// stamped with what made it that path. This is the cheap half of file
    /// watching: one walk, no note contents read, so it can run on a timer; and
    /// the same pass the planned vault database will use to decide which notes
    /// have to be re-indexed.
    pub fn signature(&self) -> Result<BTreeMap<PathBuf, Stamp>> {
        let mut out = BTreeMap::new();
        let mut stack = vec![self.root.clone()];
        while let Some(dir) = stack.pop() {
            let read = match fs::read_dir(&dir) {
                Ok(read) => read,
                // The vault root itself may vanish while we are walking it.
                Err(err) if err.kind() == io::ErrorKind::NotFound => continue,
                Err(err) => {
                    return Err(err).with_context(|| format!("reading dir {}", dir.display()));
                }
            };
            for entry in read {
                let entry =
                    entry.with_context(|| format!("reading dir entry in {}", dir.display()))?;
                let name = entry.file_name();
                let name = name.to_string_lossy();
                if name.starts_with('.') || IGNORED_DIRS.contains(&name.as_ref()) {
                    continue;
                }
                let file_type = entry.file_type()?;
                let path = entry.path();
                let rel = self.relativize(&path)?;
                if file_type.is_dir() {
                    out.insert(rel, Stamp::Dir);
                    stack.push(path);
                } else if file_type.is_file() {
                    out.insert(rel, Stamp::for_file(&entry)?);
                }
            }
        }
        Ok(out)
    }

    /// The directory walk both listings share: every file whose name `accept`
    /// takes, as a vault-relative path.
    fn walk(&self, accept: impl Fn(&str) -> bool) -> Result<Vec<VaultEntry>> {
        let mut out = Vec::new();
        let mut stack = vec![self.root.clone()];
        while let Some(dir) = stack.pop() {
            let read = match fs::read_dir(&dir) {
                Ok(read) => read,
                // Race with deletion: skip directories that vanished.
                Err(err) if err.kind() == io::ErrorKind::NotFound => continue,
                Err(err) => {
                    return Err(err).with_context(|| format!("reading dir {}", dir.display()));
                }
            };
            for entry in read {
                let entry =
                    entry.with_context(|| format!("reading dir entry in {}", dir.display()))?;
                let name = entry.file_name();
                let name = name.to_string_lossy();
                let file_type = entry.file_type()?;
                if name.starts_with('.') || IGNORED_DIRS.contains(&name.as_ref()) {
                    continue;
                }
                let path = entry.path();
                if file_type.is_dir() {
                    stack.push(path);
                } else if file_type.is_file() && accept(&name) {
                    out.push(VaultEntry {
                        path: self.relativize(path)?,
                    });
                }
            }
        }
        out.sort_by(|a, b| a.path.cmp(&b.path));
        Ok(out)
    }

    pub fn exists(&self, rel: impl AsRef<Path>) -> bool {
        self.resolve(rel).map(|p| p.is_file()).unwrap_or(false)
    }

    /// The stamp (size + mtime) of a note, without reading it — the cheap
    /// "has this changed" check. A note that cannot be stated (gone, or a
    /// path the vault refuses) has no stamp, which callers read as "not
    /// there" rather than as an error: the stamp is an optimization, and a
    /// missing one only costs a read attempt.
    pub fn stamp(&self, rel: impl AsRef<Path>) -> Option<Stamp> {
        let path = self.resolve(rel).ok()?;
        let meta = fs::metadata(&path).ok()?;
        Some(Stamp::File {
            len: meta.len(),
            mtime: meta.modified().unwrap_or(std::time::SystemTime::UNIX_EPOCH),
        })
    }

    /// Read a note. A note that is not there says **so**, in the vault-relative
    /// spelling the caller used: the raw `NotFound` under an absolute-path context
    /// reads as `reading note /home/you/vault/Endara\Session 15.md`, which tells an
    /// agent neither that the note is missing nor which name to fix. Every other
    /// failure keeps its `errno` sentence, because there the reason is not a guess.
    pub fn read(&self, rel: impl AsRef<Path>) -> Result<String> {
        let asked = rel.as_ref();
        let path = self.resolve(asked)?;
        match fs::read_to_string(&path) {
            Ok(text) => Ok(text),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
                bail!("no such note: {}", rel_text(asked))
            }
            Err(err) => Err(err).with_context(|| format!("reading note {}", rel_text(asked))),
        }
    }

    /// Write `content` to `rel`, creating parent directories as needed.
    /// Replace a note's contents **atomically** ([`crate::atomic`]): a crash, a
    /// signal, or an ENOSPC part-way through leaves the old note standing rather than
    /// an empty or half-written one. The notes are the source of truth, which is why
    /// they do not get to be written any other way.
    pub fn write(&self, rel: impl AsRef<Path>, content: &str) -> Result<()> {
        let asked = rel.as_ref();
        let path = self.resolve(asked)?;
        crate::atomic::write_file(&path, content)
            .with_context(|| format!("writing note {}", rel_text(asked)))
    }

    // ----- creating, renaming and deleting (the file tree's edits) ------

    /// Create a note at `rel`, adding `.md` when the name carries no extension,
    /// and return the vault-relative path that was created.
    ///
    /// A note Shale makes opens with **its own name as a heading** (ruled
    /// 2026-11-27): the file was just named, so the first line already says what
    /// the note is, and every door that creates one — the new-note prompt, a `gD`
    /// link that resolves to nothing — gets the same body rather than a blank file
    /// the reader has to think of a title for.
    ///
    /// Refuses to overwrite anything that already exists, so a mistyped name
    /// cannot quietly replace a note.
    pub fn create_note(&self, rel: impl AsRef<Path>) -> Result<PathBuf> {
        let rel = checked_rel(rel.as_ref())?;
        let rel = if rel.extension().is_some() {
            rel
        } else {
            rel.with_extension("md")
        };
        guard_unprotected(&rel)?;
        let path = self.resolve(&rel)?;
        if path.exists() {
            bail!("{} already exists", rel.display());
        }
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .with_context(|| format!("creating directory {}", parent.display()))?;
        }
        // Written the atomic way like every other note: a note born with a line in
        // it is exactly the case a plain write can lose half of.
        let stem = rel.file_stem().and_then(|s| s.to_str()).unwrap_or("");
        let body = if stem.is_empty() {
            String::new()
        } else {
            format!("# {stem}\n")
        };
        crate::atomic::write_file(&path, &body)
            .with_context(|| format!("creating note {}", path.display()))?;
        Ok(rel)
    }

    /// Copy a file from **outside** the vault into it at `rel`, and return the
    /// vault-relative path that was written.
    ///
    /// The copy is atomic like a note write ([`crate::atomic`]): an import that dies
    /// part-way leaves nothing behind, because a half-written image is a broken embed
    /// the author never asked for.
    ///
    /// Refuses to overwrite, so a drop can never quietly replace a note. And refuses a
    /// source that already lives in the vault: a file inside the vault moves with
    /// [`Self::rename_to`], which takes the links with it, and a *copy* of a vault file
    /// would leave the original standing with its links pointing at two files.
    pub fn import(&self, src: &Path, rel: impl AsRef<Path>) -> Result<PathBuf> {
        let rel = checked_rel(rel.as_ref())?;
        guard_unprotected(&rel)?;
        let dest = self.resolve(&rel)?;
        if dest.exists() {
            // `rel_text`, not `display`: this lands in the app's status line, and the
            // same refusal should read the same on both platforms.
            bail!("{} already exists", rel_text(&rel));
        }
        let meta = fs::metadata(src).with_context(|| format!("reading {}", src.display()))?;
        if !meta.is_file() {
            bail!("{} is not a file", src.display());
        }
        // Both sides canonicalised, because a vault root can be reached by more than
        // one spelling (`/tmp` and `/private/tmp` on macOS) and the question is whether
        // the *file* is inside the vault, not whether the strings share a prefix.
        let inside = match (src.canonicalize(), self.root.canonicalize()) {
            (Ok(src), Ok(root)) => src.starts_with(root),
            _ => false,
        };
        if inside {
            bail!(
                "{} is already in the vault: `:move` takes a vault file somewhere else",
                src.display()
            );
        }
        let bytes = fs::read(src).with_context(|| format!("reading {}", src.display()))?;
        if let Some(parent) = dest.parent() {
            fs::create_dir_all(parent)
                .with_context(|| format!("creating directory {}", parent.display()))?;
        }
        crate::atomic::write_bytes(&dest, &bytes)
            .with_context(|| format!("importing {} into {}", src.display(), rel.display()))?;
        Ok(rel)
    }

    /// [`Self::create_note`] for a name a user **typed**: text, not a path.
    /// The text is parsed by [`rel_from_text`] — `/` separates folders, a `\`
    /// is refused — which is what makes one typed name mean one note on every
    /// platform. A `PathBuf` cannot carry that distinction on Windows, where
    /// `\` is a separator: only the text can say whether `inbox\Thought` was
    /// a request for a folder or a name with an illegal character in it.
    pub fn create_note_at(&self, typed: &str) -> Result<PathBuf> {
        self.create_note(rel_from_text(typed)?)
    }

    /// [`Self::create_dir`] for a name a user typed. Same parsing as
    /// [`Self::create_note_at`].
    pub fn create_dir_at(&self, typed: &str) -> Result<()> {
        self.create_dir(rel_from_text(typed)?)
    }

    /// Create a directory (and any missing parents) inside the vault.
    pub fn create_dir(&self, rel: impl AsRef<Path>) -> Result<()> {
        let rel = checked_rel(rel.as_ref())?;
        guard_unprotected(&rel)?;
        let path = self.resolve(&rel)?;
        fs::create_dir_all(path).with_context(|| format!("creating directory {}", rel.display()))
    }

    /// Move `from` to `to` and return the new vault-relative path.
    ///
    /// The destination is validated as a name and must not exist, so a rename
    /// can never destroy another note; its parent directories are created. The
    /// source is only checked for traversal, because a vault copied in from
    /// elsewhere can hold names Shale itself would never create.
    pub fn rename(&self, from: impl AsRef<Path>, to: impl AsRef<Path>) -> Result<PathBuf> {
        let from = from.as_ref();
        let src = self.resolve(from)?;
        if !src.exists() {
            bail!("there is nothing at {} to rename", from.display());
        }
        let rel = checked_rel(to.as_ref())?;
        guard_unprotected(&rel)?;
        let dst = self.resolve(&rel)?;
        if dst.exists() {
            bail!("{} already exists", rel.display());
        }
        if let Some(parent) = dst.parent() {
            fs::create_dir_all(parent)
                .with_context(|| format!("creating directory {}", parent.display()))?;
        }
        fs::rename(&src, &dst)
            .with_context(|| format!("renaming {} to {}", src.display(), dst.display()))?;
        Ok(rel)
    }

    /// [`Self::rename`] whose destination is a name a user **typed** — text,
    /// not a path, parsed exactly as [`Self::create_note_at`] parses it.
    pub fn rename_to(&self, from: impl AsRef<Path>, typed_to: &str) -> Result<PathBuf> {
        self.rename(from, rel_from_text(typed_to)?)
    }

    /// Delete one note. A directory is refused: use [`Self::delete_dir`].
    pub fn delete(&self, rel: impl AsRef<Path>) -> Result<()> {
        let rel = rel.as_ref();
        guard_unprotected(rel)?;
        let path = self.resolve(rel)?;
        let meta = fs::symlink_metadata(&path)
            .with_context(|| format!("looking up {}", path.display()))?;
        if meta.is_dir() {
            bail!("{} is a folder, not a note", rel.display());
        }
        fs::remove_file(&path).with_context(|| format!("deleting {}", path.display()))
    }

    /// Delete a folder, refusing one that still holds anything. That guard is what
    /// keeps a stray keypress from taking a whole branch of the vault with it.
    pub fn delete_dir(&self, rel: impl AsRef<Path>) -> Result<()> {
        let rel = rel.as_ref();
        guard_unprotected(rel)?;
        let path = self.resolve(rel)?;
        let meta = fs::symlink_metadata(&path)
            .with_context(|| format!("looking up {}", path.display()))?;
        if !meta.is_dir() {
            bail!("{} is not a folder", rel.display());
        }
        if fs::read_dir(&path)?.next().is_some() {
            bail!("{} is not empty", rel.display());
        }
        fs::remove_dir(&path).with_context(|| format!("deleting folder {}", path.display()))
    }

    /// Find the vault entry a wiki-link target refers to, using Obsidian's
    /// shortest-unique-name resolution rules:
    /// 1. exact relative-path match (with or without `.md`),
    /// 2. unique case-insensitive match on the file stem.
    ///
    /// `target` is a raw wiki-link target (no alias, no heading anchor).
    pub fn resolve_link(&self, target: &str, entries: &[VaultEntry]) -> Result<Option<VaultEntry>> {
        // The rules live in [`LinkResolver`]; this single-link convenience
        // builds the tables per call (O(entries), same as the old scan).
        // Batch callers build one [`LinkResolver`] and resolve in O(1).
        Ok(LinkResolver::new(entries).resolve_link(target).cloned())
    }

    /// Find the attachment an embed target refers to (`![[diagram.png]]`), with
    /// the same shortest-unique-name rules as [`Self::resolve_link`]:
    /// 1. exact relative-path match,
    /// 2. case-insensitive relative-path match,
    /// 3. case-insensitive match on the file name (`diagram.png`) or the stem
    ///    (`diagram`), the shortest path winning a tie.
    ///
    /// Unlike a note link, an attachment keeps its extension, so both a bare
    /// stem and a full file name are worth trying: Obsidian accepts either.
    pub fn resolve_attachment(&self, target: &str, entries: &[VaultEntry]) -> Option<VaultEntry> {
        // Rules in [`LinkResolver`]; see [`Self::resolve_link`] on the
        // per-call cost and batch callers.
        LinkResolver::new(entries)
            .resolve_attachment(target)
            .cloned()
    }

    /// Notes that link to `rel` (backlinks).
    pub fn backlinks(
        &self,
        rel: impl AsRef<Path>,
        entries: &[VaultEntry],
    ) -> Result<Vec<VaultEntry>> {
        let rel = rel.as_ref();
        let Some(self_entry) = entries.iter().find(|e| e.path == rel) else {
            return Ok(Vec::new());
        };
        let mut out = Vec::new();
        let resolver = LinkResolver::new(entries);
        for entry in entries {
            if entry.path == rel {
                continue;
            }
            let text = self.read(&entry.path).unwrap_or_default();
            let links = crate::markdown::extract_wikilinks(&text);
            for link in links {
                if resolver.resolve_link(&link.target) == Some(self_entry) {
                    out.push(entry.clone());
                    break;
                }
            }
        }
        Ok(out)
    }
}

/// The files the app treats as a picture: what an embed can show, and besides a
/// markdown note, the only thing an import will carry into the vault. One list, so the
/// import, the tree and the embed cannot disagree about what an image is.
///
/// Deliberately short: these are the formats a note app can be expected to *show*, not
/// every format a decoder exists for. A `.tiff` a scanner produced is refused out loud
/// rather than imported as an embed that paints nothing.
pub fn is_image_name(name: &str) -> bool {
    // A name that *starts* with the extension (`.png`) has no extension: it is a
    // hidden file called `png`, and the app has no picture by that name to show.
    let Some((stem, ext)) = name.rsplit_once('.') else {
        return false;
    };
    !stem.is_empty()
        && matches!(
            ext.to_ascii_lowercase().as_str(),
            "png" | "jpg" | "jpeg" | "gif" | "webp" | "svg" | "bmp"
        )
}

/// A markdown note, by the same test the vault walks with.
pub fn is_note_name(name: &str) -> bool {
    name.ends_with(".md")
}

/// Validate a vault-relative path that Shale is about to **create**: every
/// component must be a name a vault can hold, and the path may not traverse.
/// Returns the same path with any `.` components dropped.
pub(crate) fn checked_rel(rel: &Path) -> Result<PathBuf> {
    if rel.as_os_str().is_empty() {
        bail!("a name cannot be empty");
    }
    // The refusal has to look at the *typed text*, before it is split into
    // components. On unix `Path::components` never splits on `\`, so the
    // per-component rule below would see one clean name — and `check_name`
    // carries `\` on its forbidden list, catching it there. On Windows the
    // opposite holds: `components` splits on `\`, so the character is gone
    // before the per-component rule runs, and a joined path like `inbox\Thought`
    // would otherwise trip a text-level check meant for typed backslashes.
    // Checking each component's own text on Windows catches a `\` that survives
    // the split (an embedded one in the name); the same refusal on both
    // platforms is what keeps a vault portable, since a name legal on ext4 is
    // not legal on Windows.
    #[cfg(unix)]
    if rel.as_os_str().to_string_lossy().contains('\\') {
        bail!("`\\` is not allowed in a note name ({})", rel.display());
    }
    #[cfg(not(unix))]
    let check_backslash = |name: &std::ffi::OsStr| -> Result<()> {
        if name.to_string_lossy().contains('\\') {
            bail!("`\\` is not allowed in a note name ({})", rel.display());
        }
        Ok(())
    };
    let mut out = PathBuf::new();
    for comp in rel.components() {
        match comp {
            Component::Normal(c) => {
                #[cfg(not(unix))]
                check_backslash(c)?;
                let name = c
                    .to_str()
                    .with_context(|| format!("{} is not valid utf-8", rel.display()))?;
                check_name(name, rel)?;
                out.push(c);
            }
            Component::ParentDir | Component::CurDir => {
                bail!("path traversal is not allowed: {}", rel.display());
            }
            _ => bail!("invalid path component in: {}", rel.display()),
        }
    }
    Ok(out)
}

/// Reject a file or folder name that cannot live in a vault: Obsidian's
/// forbidden characters, control characters, the names that mean "this folder"
/// or "its parent", and a trailing `.` or space, which Obsidian also refuses.
fn check_name(name: &str, rel: &Path) -> Result<()> {
    if name.is_empty() {
        bail!("a name cannot be empty");
    }
    if name == "." || name == ".." {
        bail!("`{name}` is not a name a note can have");
    }
    for c in name.chars() {
        if FORBIDDEN_NAME_CHARS.contains(&c) {
            bail!("`{c}` is not allowed in a note name ({})", rel.display());
        }
        if c.is_control() {
            bail!(
                "control characters are not allowed in a note name ({})",
                rel.display()
            );
        }
    }
    if name.ends_with('.') || name.ends_with(' ') {
        bail!(
            "a note name cannot end with `{}` ({})",
            if name.ends_with('.') { '.' } else { ' ' },
            rel.display()
        );
    }
    Ok(())
}

/// Refuse to touch anything under a dot directory, which is where the vault's
/// own machinery (`.obsidian`, `.shale`, `.git`) lives.
pub(crate) fn guard_unprotected(rel: &Path) -> Result<()> {
    for comp in rel.components() {
        if let Component::Normal(c) = comp
            && c.to_string_lossy().starts_with('.')
        {
            bail!("{} is not vault content", rel.display());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A typed path means the same folders on every platform: `rel_from_text`
    /// splits on `/` where `PathBuf::from` would keep the whole string as one
    /// name on Windows, and the round trip back through `rel_text` is exact.
    #[test]
    fn a_typed_path_splits_into_the_same_path_everywhere() {
        let rel = rel_from_text("inbox/Thought.md").unwrap();
        assert_eq!(rel.components().count(), 2);
        assert_eq!(rel_text(&rel), "inbox/Thought.md");
        // Empty segments (a doubled or leading slash) fold away rather than
        // becoming a name, so one path written two ways compares as one path.
        assert_eq!(
            rel_text(rel_from_text("inbox//Thought.md").unwrap()),
            "inbox/Thought.md"
        );
        // A typed backslash is refused on every platform, not quietly turned
        // into a folder on the one platform whose separator it is.
        assert!(rel_from_text("bad\\name").is_err());
    }

    fn fixture() -> Result<(tempfile::TempDir, Vault)> {
        let dir = tempfile::tempdir()?;
        let root = dir.path().to_path_buf();
        fs::create_dir_all(root.join("notes"))?;
        fs::create_dir_all(root.join(".obsidian"))?;
        fs::create_dir_all(root.join("assets"))?;
        fs::write(root.join("Welcome.md"), "Link to [[Another Note]].")?;
        fs::write(root.join("notes/Another Note.md"), "Back to [[welcome]].")?;
        fs::write(root.join(".obsidian/config.json"), "{}")?;
        fs::write(root.join("notes/ignored.txt"), "not markdown")?;
        fs::write(root.join("assets/Diagram.png"), "not really a png")?;
        Ok((dir, Vault::open(root)?))
    }

    /// An import copies the bytes, keeps the name, creates the folder it lands in, and
    /// leaves the file outside the vault where it was.
    #[test]
    fn an_import_copies_the_bytes_and_keeps_the_name() -> Result<()> {
        let (_dir, vault) = fixture()?;
        let outside = tempfile::tempdir()?;
        let src = outside.path().join("map.png");
        fs::write(&src, [0x89, b'P', b'N', b'G'])?;

        assert_eq!(
            vault.import(&src, "inbox/deep/map.png")?,
            PathBuf::from("inbox/deep/map.png"),
            "the folders a drop lands in are created on the way"
        );
        assert_eq!(
            fs::read(vault.resolve("inbox/deep/map.png")?)?,
            vec![0x89, b'P', b'N', b'G'],
            "and no text handling touched the bytes"
        );
        assert!(src.is_file(), "an import copies; it does not move");
        Ok(())
    }

    /// Dropping the same screenshot in twice must not quietly replace the one the
    /// author has been embedding.
    #[test]
    fn an_import_refuses_to_overwrite() -> Result<()> {
        let (_dir, vault) = fixture()?;
        let outside = tempfile::tempdir()?;
        let src = outside.path().join("Deep.md");
        fs::write(&src, "an impostor")?;

        vault.write("notes/Deep.md", "what the author wrote")?;
        let err = vault.import(&src, "notes/Deep.md").unwrap_err().to_string();
        assert!(err.contains("already exists"), "{err}");
        assert_eq!(
            fs::read_to_string(vault.resolve("notes/Deep.md")?)?,
            "what the author wrote",
            "the note in the vault still holds what it held"
        );
        Ok(())
    }

    /// Inside the vault a file **moves** — `rename_to` takes the links with it. A copy
    /// would leave the original standing with its links pointing at two files.
    #[test]
    fn a_file_already_in_the_vault_is_not_copied() -> Result<()> {
        let (_dir, vault) = fixture()?;
        let inside = vault.resolve("Welcome.md")?;
        let err = vault
            .import(&inside, "other/Welcome.md")
            .unwrap_err()
            .to_string();
        assert!(err.contains("already in the vault"), "{err}");
        assert!(
            !vault.resolve("other/Welcome.md")?.exists(),
            "and no second copy appeared"
        );
        Ok(())
    }

    /// The vault's own machinery is not vault content, so a drop cannot write there.
    #[test]
    fn an_import_refuses_a_hidden_destination() -> Result<()> {
        let (_dir, vault) = fixture()?;
        let outside = tempfile::tempdir()?;
        let src = outside.path().join("x.png");
        fs::write(&src, b"png")?;
        let err = vault
            .import(&src, ".obsidian/x.png")
            .unwrap_err()
            .to_string();
        assert!(err.contains("not vault content"), "{err}");
        Ok(())
    }

    /// A folder is not a file to import: the filter in the app refuses it by name, and
    /// the vault refuses it by what it is, so neither depends on the other.
    #[test]
    fn a_folder_is_not_a_file_to_import() -> Result<()> {
        let (_dir, vault) = fixture()?;
        let outside = tempfile::tempdir()?;
        let err = vault
            .import(outside.path(), "assets/box.png")
            .unwrap_err()
            .to_string();
        assert!(err.contains("is not a file"), "{err}");
        Ok(())
    }

    /// The image list is the app's whole answer to "is this a picture", so it is
    /// checked case-insensitively and refuses the formats a note app cannot show.
    #[test]
    fn the_image_filter_takes_what_a_note_app_can_show() {
        for name in ["a.png", "A.PNG", "photo.JPG", "x.jpeg", "y.webp", "z.svg"] {
            assert!(is_image_name(name), "{name} is an image");
        }
        for name in [
            "a.md",
            "notes.txt",
            "no extension",
            "x.tiff",
            "y.pdf",
            ".png",
        ] {
            assert!(!is_image_name(name), "{name} is not");
        }
    }

    /// A relative path's text form is `/`-joined however the components were assembled, so a
    /// graph label, an index key and a folder prefix all name the same note on a platform whose
    /// separator is not `/`.
    #[test]
    fn a_relative_path_is_written_with_slashes() {
        let mut joined = PathBuf::new();
        joined.push("notes");
        joined.push("Another Note.md");
        assert_eq!(rel_text(&joined), "notes/Another Note.md");
        // A `.` or a doubled separator is not part of a note's identity, so it does not survive
        // into the text that is used as an identity.
        assert_eq!(rel_text("notes//./a.md"), "notes/a.md");
    }

    #[test]
    fn lists_attachments_as_well_as_notes() -> Result<()> {
        let (_dir, vault) = fixture()?;
        let paths: Vec<_> = vault
            .list_attachments()?
            .iter()
            .map(|e| e.path.clone())
            .collect();
        assert_eq!(
            paths,
            vec![
                PathBuf::from("assets/Diagram.png"),
                PathBuf::from("notes/ignored.txt")
            ],
            "everything that is not a note, and no dot directories"
        );
        Ok(())
    }

    /// A query note is its own kind of file: not a note, and not an attachment. The
    /// attachment half is the load-bearing one — a `.shq` left in that list would let
    /// `![[my-query]]` resolve to it and then paint it as a broken image, which is a
    /// colour disagreeing with a resolution. Left out, the embed is a ghost until
    /// P4.3's query branch lands, and a ghost is the honest answer.
    #[test]
    fn a_query_note_is_neither_a_note_nor_an_attachment() -> Result<()> {
        let (_dir, vault) = fixture()?;
        vault.write("queries/Party.shq", "SELECT note FROM props\n")?;
        let queries: Vec<_> = vault
            .list_queries()?
            .iter()
            .map(|e| e.path.clone())
            .collect();
        assert_eq!(queries, vec![PathBuf::from("queries/Party.shq")]);
        for listed in [vault.list_attachments()?, vault.list_markdown()?] {
            assert!(
                !listed
                    .iter()
                    .any(|e| e.path.extension().is_some_and(|x| x == "shq")),
                "a query note showed up in a list it is not part of"
            );
        }
        let entries = vault.list_attachments()?;
        assert!(
            vault.resolve_attachment("Party", &entries).is_none(),
            "an embed of a query must not resolve as an attachment yet"
        );
        Ok(())
    }

    #[test]
    fn resolve_attachment_by_path_name_or_stem() -> Result<()> {
        let (_dir, vault) = fixture()?;
        let entries = vault.list_attachments()?;

        assert_eq!(
            vault
                .resolve_attachment("assets/Diagram.png", &entries)
                .unwrap()
                .path,
            PathBuf::from("assets/Diagram.png")
        );
        // Case-insensitive path, and a bare name or stem anywhere in the vault.
        assert_eq!(
            vault
                .resolve_attachment("assets/diagram.PNG", &entries)
                .unwrap()
                .path,
            PathBuf::from("assets/Diagram.png")
        );
        assert_eq!(
            vault.resolve_attachment("Diagram", &entries).unwrap().path,
            PathBuf::from("assets/Diagram.png")
        );
        assert!(vault.resolve_attachment("missing.png", &entries).is_none());
        assert!(vault.resolve_attachment("", &entries).is_none());
        Ok(())
    }

    #[test]
    fn lists_markdown_sorted_and_skips_hidden() -> Result<()> {
        let (_dir, vault) = fixture()?;
        let entries = vault.list_markdown()?;
        let paths: Vec<_> = entries.iter().map(|e| e.path.clone()).collect();
        assert_eq!(
            paths,
            vec![
                PathBuf::from("Welcome.md"),
                PathBuf::from("notes/Another Note.md")
            ]
        );
        Ok(())
    }

    #[test]
    fn rejects_path_traversal() {
        let dir = tempfile::tempdir().unwrap();
        let vault = Vault::open(dir.path()).unwrap();
        assert!(vault.resolve("../escape.md").is_err());
        assert!(vault.resolve("/absolute.md").is_err());
        assert!(vault.resolve("a/../../b.md").is_err());
        assert!(vault.resolve("ok/sub.md").is_ok());
    }

    #[test]
    fn write_creates_parents_and_read_roundtrips() -> Result<()> {
        let (_dir, vault) = fixture()?;
        vault.write("deep/nested/new.md", "hello")?;
        assert_eq!(vault.read("deep/nested/new.md")?, "hello");
        Ok(())
    }

    #[test]
    fn lists_folders_including_empty_ones() -> Result<()> {
        let (_dir, vault) = fixture()?;
        vault.create_dir("inbox/empty")?;
        let paths: Vec<_> = vault.list_dirs()?.iter().map(|e| e.path.clone()).collect();
        assert_eq!(
            paths,
            vec![
                PathBuf::from("assets"),
                PathBuf::from("inbox"),
                PathBuf::from("inbox/empty"),
                PathBuf::from("notes")
            ],
            "every folder, however empty, and no dot directories"
        );
        Ok(())
    }

    #[test]
    fn resolve_link_exact_and_by_stem() -> Result<()> {
        let (_dir, vault) = fixture()?;
        let entries = vault.list_markdown()?;

        let by_stem = vault.resolve_link("Another Note", &entries)?.unwrap();
        assert_eq!(by_stem.path, PathBuf::from("notes/Another Note.md"));

        // Case-insensitive stem match.
        let by_case = vault.resolve_link("welcome", &entries)?.unwrap();
        assert_eq!(by_case.path, PathBuf::from("Welcome.md"));

        // Exact relative path with extension.
        let exact = vault
            .resolve_link("notes/Another Note.md", &entries)?
            .unwrap();
        assert_eq!(exact.path, PathBuf::from("notes/Another Note.md"));

        assert!(vault.resolve_link("missing", &entries)?.is_none());
        Ok(())
    }

    /// The alias rule is fourth, not first: it answers a link nothing else answers, and
    /// it never takes one a file already answers.
    #[test]
    fn an_alias_resolves_only_when_no_file_rule_answers_it() {
        let entries: Vec<VaultEntry> = [
            "notes/Another Note.md",
            "notes/anon.md",
            "deep/deeper/Goblin.md",
            "Goblin.md",
        ]
        .iter()
        .map(|p| VaultEntry {
            path: PathBuf::from(p),
        })
        .collect();
        let aliases = vec![
            ("Anon".to_string(), "notes/Another Note.md".to_string()),
            ("Hobgoblin".to_string(), "deep/deeper/Goblin.md".to_string()),
            ("Goblin".to_string(), "notes/Another Note.md".to_string()),
            ("Ghost".to_string(), "notes/Gone.md".to_string()),
        ];
        let r = LinkResolver::new(&entries).with_aliases(&aliases);

        // Nothing else answers `Hobgoblin`, so the alias does, case-insensitively.
        assert_eq!(
            r.resolve_link("Hobgoblin").unwrap().path,
            PathBuf::from("deep/deeper/Goblin.md")
        );
        assert_eq!(
            r.resolve_link("  hobgoblin ").unwrap().path,
            PathBuf::from("deep/deeper/Goblin.md")
        );
        // A note actually called `anon.md` keeps `[[anon]]`, and a declared alias that
        // equals a real stem loses to that stem. An alias connects; it never steals.
        assert_eq!(
            r.resolve_link("anon").unwrap().path,
            PathBuf::from("notes/anon.md")
        );
        assert_eq!(
            r.resolve_link("Goblin").unwrap().path,
            PathBuf::from("Goblin.md")
        );
        // An alias declared by a note that is not in the vault names nothing.
        assert!(r.resolve_link("Ghost").is_none());
        // An attachment is never aliased.
        assert!(r.resolve_attachment("Hobgoblin").is_none());
        // And without the aliases the same resolver says nothing about `Hobgoblin`.
        assert!(
            LinkResolver::new(&entries)
                .resolve_link("Hobgoblin")
                .is_none()
        );
    }

    /// The table-based resolver must keep the scan's exact tie and
    /// fallback rules — this test is the drift guard for the refactor
    /// that replaced the per-link scans (graph-open delay, 2026-11-03).
    #[test]
    fn link_resolver_ties_suffix_and_attachment_rules() {
        let entries: Vec<VaultEntry> = [
            "a/Idea.md",
            "notes/idea.md",
            "z/b/c/Idea.md",
            "img/Diagram.PNG",
        ]
        .iter()
        .map(|p| VaultEntry {
            path: PathBuf::from(p),
        })
        .collect();
        let r = LinkResolver::new(&entries);

        // Stem tie: shortest path wins; among equal lengths, the first
        // in scan order wins.
        assert_eq!(
            r.resolve_link("idea").unwrap().path,
            PathBuf::from("a/Idea.md")
        );
        // Bare path gets `.md` appended (resolve_link step 1's half).
        assert_eq!(
            r.resolve_link("z/b/c/Idea").unwrap().path,
            PathBuf::from("z/b/c/Idea.md")
        );
        // Empty and whitespace targets resolve to nothing.
        assert!(r.resolve_link("  ").is_none());
        assert!(r.resolve_attachment("").is_none());

        // Attachments: exact path, case-insensitive path, file name, and
        // bare stem all reach the same entry.
        for target in [
            "img/Diagram.PNG",
            "IMG/diagram.png",
            "Diagram.PNG",
            "diagram",
        ] {
            assert_eq!(
                r.resolve_attachment(target).unwrap().path,
                PathBuf::from("img/Diagram.PNG"),
                "attachment target {target:?}"
            );
        }
        // Backslashes in a target normalize (Obsidian accepts them).
        assert_eq!(
            r.resolve_attachment("img\\Diagram.PNG").unwrap().path,
            PathBuf::from("img/Diagram.PNG")
        );
    }

    #[test]
    fn backlinks_found() -> Result<()> {
        let (_dir, vault) = fixture()?;
        let entries = vault.list_markdown()?;
        let links = vault.backlinks("Welcome.md", &entries)?;
        assert_eq!(links.len(), 1);
        assert_eq!(links[0].path, PathBuf::from("notes/Another Note.md"));
        Ok(())
    }

    #[test]
    fn open_missing_dir_fails() {
        assert!(Vault::open("/definitely/not/a/vault/here").is_err());
    }

    #[test]
    fn create_note_adds_the_extension_and_its_parents() -> Result<()> {
        let (_dir, vault) = fixture()?;
        assert_eq!(
            vault.create_note("notes/Idea")?,
            PathBuf::from("notes/Idea.md"),
            "a bare name becomes a note, and the folder is created on the way"
        );
        assert_eq!(
            vault.read("notes/Idea.md")?,
            "# Idea\n",
            "and the note is born with its name as its heading"
        );
        Ok(())
    }

    #[test]
    fn create_rename_and_delete_round_trip() -> Result<()> {
        let (_dir, vault) = fixture()?;
        vault.create_note("inbox/Thought.md")?;
        assert_eq!(
            vault.rename("inbox/Thought.md", "notes/Thought.md")?,
            PathBuf::from("notes/Thought.md")
        );
        assert!(!vault.exists("inbox/Thought.md"));
        assert_eq!(
            vault.read("notes/Thought.md")?,
            "# Thought\n",
            "and a rename carries the body it was born with"
        );
        vault.delete("notes/Thought.md")?;
        assert!(!vault.exists("notes/Thought.md"));
        Ok(())
    }

    #[test]
    fn an_edit_never_overwrites_or_replaces() -> Result<()> {
        let (_dir, vault) = fixture()?;
        // Creating over a note that exists would lose it.
        assert!(vault.create_note("Welcome.md").is_err());
        // So would renaming onto one.
        assert!(vault.rename("Welcome.md", "notes/Another Note.md").is_err());
        assert!(vault.exists("Welcome.md"));
        assert!(vault.exists("notes/Another Note.md"));
        // And a missing source is an error, not a silent move.
        assert!(vault.rename("nope.md", "elsewhere.md").is_err());
        Ok(())
    }

    #[test]
    fn names_a_vault_cannot_hold_are_refused() -> Result<()> {
        let (_dir, vault) = fixture()?;
        for name in [
            "quote\".md",
            "star*.md",
            "angle<.md",
            "colon:.md",
            "pipe|.md",
            "question?.md",
            "back\\\\slash.md",
            "trailing.",
            "trailing ",
            "",
            ".",
            "..",
        ] {
            // Typed text, the way the prompt hands a name over: the parse is
            // where a typed `\` is refused on every platform.
            assert!(
                vault.create_note_at(name).is_err(),
                "`{name}` is not a name Shale should create"
            );
        }
        assert_eq!(
            vault.create_note_at("new/folder/name.md")?,
            PathBuf::from("new/folder/name.md"),
            "`/` separates folders, so it is only forbidden inside a single name"
        );
        // A name Obsidian forbids, so the vault stays openable there.
        assert!(vault.create_dir_at("notes/a:b").is_err());
        // And nothing under a dot directory is vault content.
        assert!(vault.create_note(".shale/secret.md").is_err());
        assert!(vault.delete(".obsidian/config.json").is_err());
        assert!(vault.exists(".obsidian/config.json"));
        Ok(())
    }

    #[test]
    fn delete_refuses_a_folder_and_a_folder_with_notes_in_it() -> Result<()> {
        let (_dir, vault) = fixture()?;
        assert!(
            vault.delete("notes").is_err(),
            "a folder is not a note, and deleting one recursively is not `delete`"
        );
        assert!(vault.delete_dir("notes").is_err(), "it still holds notes");
        assert!(vault.exists("notes/Another Note.md"));
        vault.create_dir("empty")?;
        vault.delete_dir("empty")?;
        assert!(!vault.resolve("empty")?.exists());
        assert!(
            vault.delete_dir("Welcome.md").is_err(),
            "that is not a folder"
        );
        Ok(())
    }
}
