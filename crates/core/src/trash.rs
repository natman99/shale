//! The trash: what a deleted note becomes instead of what it used to be.
//!
//! A vault keeps its own trash at `.shale/trash/`, not the operating system's:
//! the note belongs to the vault, it travels with the vault, and a folder the
//! reader can open is easier to trust than a system location they cannot find.
//! The walk already ignores `.shale` ([`crate::vault`]), so a trashed note is
//! invisible to the tree, the index and the watcher without any new exclusion.
//!
//! Each deletion is one directory named for the moment it happened, holding the
//! note under **its own vault-relative path**:
//!
//! ```text
//! .shale/trash/1763594412/Deep/Note.md      deleted at that second from Deep/Note.md
//! .shale/trash/1763594412-2/Deep/Note.md    the same path, deleted again
//! ```
//!
//! The path is the record, so there is no manifest to keep honest: a restore is
//! a move back to the path the trash is already spelling. The stamp directory is
//! what lets the same note be deleted twice without either copy losing its way
//! home, and it is why the name inside the trash never has to be decorated with
//! a suffix that would read like part of the note's own name.
//!
//! Nothing here is automatic: no retention policy, no purge after N days. A note
//! stays until the reader restores it or empties the trash, because a trash that
//! quietly forgets is worse than one that does not.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use anyhow::{Result, bail};

use crate::vault::{Vault, rel_text};

/// The vault-relative folder holding the trash.
#[must_use]
pub fn trash_rel() -> PathBuf {
    Path::new(".shale").join("trash")
}

/// One note sitting in the trash.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrashedNote {
    /// Where it is now, vault-relative: `.shale/trash/<stamp>/<origin>`. This is
    /// the handle [`restore`] and [`purge`] take.
    ///
    /// [`restore`]: Vault::restore
    /// [`purge`]: Vault::purge
    pub trash_rel: PathBuf,
    /// Where it came from, vault-relative — the trash path with the trash folder
    /// and the stamp directory taken off.
    pub origin: PathBuf,
    /// When it was deleted, read from the stamp directory's name. A file edited
    /// by hand in a file manager keeps its deletion time rather than claiming
    /// its edit time.
    pub deleted_at: SystemTime,
}

impl Vault {
    /// Move a note out of the vault and into the trash, recording where it was.
    ///
    /// Returns the trash entry, whose `trash_rel` is what a later restore takes.
    /// Folders are not trashed: an empty folder has nothing to protect and a
    /// folder with notes in it is refused by [`delete_dir`](Vault::delete_dir)
    /// anyway, so the trash holds notes and attachments only.
    pub fn to_trash(&self, rel: impl AsRef<Path>) -> Result<TrashedNote> {
        let rel = rel.as_ref();
        crate::vault::guard_unprotected(rel)?;
        let src = self.resolve(rel)?;
        if !src.is_file() {
            bail!("{} is not a note that can be trashed", rel_text(rel));
        }
        let stamp = self.next_stamp(rel)?;
        let dst = self.resolve(trash_rel().join(&stamp).join(rel))?;
        if let Some(parent) = dst.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::rename(&src, &dst).map_err(|e| anyhow::anyhow!("trashing {}: {e}", rel_text(rel)))?;
        Ok(TrashedNote {
            trash_rel: trash_rel().join(&stamp).join(rel),
            origin: rel.to_path_buf(),
            deleted_at: stamp_time(&stamp),
        })
    }

    /// Everything in the trash, most recently deleted first.
    pub fn trashed(&self) -> Result<Vec<TrashedNote>> {
        let root = self.resolve(trash_rel())?;
        let mut found = Vec::new();
        if !root.is_dir() {
            return Ok(found);
        }
        for stamp in fs::read_dir(&root)? {
            let stamp = stamp?;
            if !stamp.path().is_dir() {
                continue;
            }
            let name = stamp.file_name().to_string_lossy().to_string();
            let deleted_at = stamp_time(Path::new(&name));
            let mut stack = vec![stamp.path()];
            while let Some(dir) = stack.pop() {
                for entry in fs::read_dir(&dir)? {
                    let entry = entry?;
                    let path = entry.path();
                    if path.is_dir() {
                        stack.push(path);
                        continue;
                    }
                    let Ok(origin) = path.strip_prefix(stamp.path()) else {
                        continue;
                    };
                    found.push(TrashedNote {
                        trash_rel: trash_rel().join(Path::new(&name)).join(origin),
                        origin: origin.to_path_buf(),
                        deleted_at,
                    });
                }
            }
        }
        found.sort_by(|a, b| {
            b.deleted_at
                .cmp(&a.deleted_at)
                .then_with(|| rel_text(&a.origin).cmp(&rel_text(&b.origin)))
        });
        Ok(found)
    }

    /// Move a trashed note back to where it came from, and say where it landed.
    ///
    /// Refuses, changing nothing, if something else has taken the original path
    /// in the meantime — overwriting a note the reader wrote since is the one
    /// thing a trash can be blamed for.
    pub fn restore(&self, at: impl AsRef<Path>) -> Result<PathBuf> {
        let in_trash = self.trash_path(at.as_ref())?;
        let Some(origin) = origin_of(at.as_ref()) else {
            bail!("{} is not a trashed note", rel_text(at.as_ref()));
        };
        if self.exists(&origin) {
            bail!(
                "{} already exists, so {} stays in the trash",
                rel_text(&origin),
                rel_text(at.as_ref())
            );
        }
        let dst = self.resolve(&origin)?;
        if let Some(parent) = dst.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::rename(&in_trash, &dst)
            .map_err(|e| anyhow::anyhow!("restoring {}: {e}", rel_text(&origin)))?;
        prune_empty(self, &in_trash);
        Ok(origin)
    }

    /// Remove one trashed note for good.
    pub fn purge(&self, at: impl AsRef<Path>) -> Result<()> {
        let in_trash = self.trash_path(at.as_ref())?;
        fs::remove_file(&in_trash)
            .map_err(|e| anyhow::anyhow!("purging {}: {e}", rel_text(at.as_ref())))?;
        prune_empty(self, &in_trash);
        Ok(())
    }

    /// Remove everything in the trash for good, and say how many notes that was.
    pub fn empty_trash(&self) -> Result<usize> {
        let root = self.resolve(trash_rel())?;
        if !root.is_dir() {
            return Ok(0);
        }
        let mut count = 0;
        let mut stack = vec![root.clone()];
        while let Some(dir) = stack.pop() {
            for entry in fs::read_dir(&dir)? {
                let path = entry?.path();
                if path.is_dir() {
                    stack.push(path);
                } else {
                    count += 1;
                }
            }
        }
        fs::remove_dir_all(&root)?;
        Ok(count)
    }

    /// The stamp directory this deletion should use: the current second, with
    /// `-2`, `-3` after it if the same path was already trashed in that second.
    fn next_stamp(&self, rel: &Path) -> Result<PathBuf> {
        let secs = std::time::SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or(Duration::from_secs(0))
            .as_secs();
        for n in 0..u32::MAX {
            let name = if n == 0 {
                secs.to_string()
            } else {
                format!("{secs}-{n}")
            };
            let candidate = self.resolve(trash_rel().join(Path::new(&name)).join(rel))?;
            if !candidate.exists() {
                return Ok(PathBuf::from(name));
            }
        }
        bail!("the trash is holding the same note too many times in one second")
    }

    /// Resolve a path that must be a trashed note: inside the trash folder, and
    /// deep enough to name an origin.
    fn trash_path(&self, rel: &Path) -> Result<PathBuf> {
        let abs = self.resolve(rel)?;
        let root = self.resolve(trash_rel())?;
        abs.strip_prefix(&root)
            .map_err(|_| anyhow::anyhow!("{} is not in the trash", rel_text(rel)))?;
        if abs.components().count() <= root.components().count() + 1 {
            bail!("{} is the trash itself, not a note in it", rel_text(rel));
        }
        Ok(abs)
    }
}

/// The path a trash entry stands for: the trash folder and the stamp directory
/// taken off. `None` when the path is not deep enough to be a note in the trash.
///
/// The app needs this for its own wording — a purge names the note by where it
/// came from, not by the folder it is sitting in — and it is the same arithmetic
/// [`Vault::restore`] does to find its destination, so the two cannot disagree.
#[must_use]
pub fn origin_of(at: &Path) -> Option<PathBuf> {
    let origin = at
        .strip_prefix(trash_rel())
        .ok()?
        .components()
        .skip(1)
        .collect::<PathBuf>();
    (!origin.as_os_str().is_empty()).then_some(origin)
}

/// The moment a stamp directory names, or the epoch when the name is not one
/// this code wrote (a folder the reader made by hand).
fn stamp_time(stamp: &Path) -> SystemTime {
    let name = stamp.file_name().map(|s| s.to_string_lossy().to_string());
    let secs = match name {
        Some(name) => name
            .split('-')
            .next()
            .unwrap_or("")
            .parse::<u64>()
            .unwrap_or(0),
        None => 0,
    };
    UNIX_EPOCH + Duration::from_secs(secs)
}

/// Take the directories a restore or purge just emptied out of the trash, so a
/// vault does not accumulate a folder for every deletion.
fn prune_empty(vault: &Vault, removed: &Path) {
    let Ok(root) = vault.resolve(trash_rel()) else {
        return;
    };
    let mut dir = removed.parent().map(Path::to_path_buf);
    while let Some(current) = dir {
        if current == root {
            break;
        }
        match fs::remove_dir(&current) {
            Ok(()) => dir = current.parent().map(Path::to_path_buf),
            Err(_) => break,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> Result<(tempfile::TempDir, Vault)> {
        let dir = tempfile::tempdir()?;
        let vault = Vault::open(dir.path())?;
        vault.write(Path::new("Deep/Note.md"), "# Note\n")?;
        Ok((dir, vault))
    }

    /// The trash is a move, not an unlink: the bytes survive under the path the
    /// note had, and the vault no longer holds it.
    #[test]
    fn trashing_moves_the_note_and_remembers_where_it_was() -> Result<()> {
        let (_d, vault) = fixture()?;
        let entry = vault.to_trash("Deep/Note.md")?;
        assert_eq!(entry.origin, PathBuf::from("Deep/Note.md"));
        assert!(!vault.exists("Deep/Note.md"));
        assert!(vault.resolve(&entry.trash_rel)?.is_file());
        let listed = vault.trashed()?;
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].origin, PathBuf::from("Deep/Note.md"));
        assert_eq!(listed[0].trash_rel, entry.trash_rel);
        Ok(())
    }

    /// A restore is the move back, to the path the trash is spelling — not to
    /// wherever the file happens to be sitting.
    #[test]
    fn restoring_puts_the_note_back_where_it_came_from() -> Result<()> {
        let (_d, vault) = fixture()?;
        let entry = vault.to_trash("Deep/Note.md")?;
        let back = vault.restore(&entry.trash_rel)?;
        assert_eq!(back, PathBuf::from("Deep/Note.md"));
        assert_eq!(vault.read("Deep/Note.md")?, "# Note\n");
        assert!(vault.trashed()?.is_empty());
        Ok(())
    }

    /// The same note deleted twice keeps both copies and both ways home, which
    /// is what the stamp directory is for.
    #[test]
    fn the_same_path_can_be_trashed_twice() -> Result<()> {
        let (_d, vault) = fixture()?;
        let first = vault.to_trash("Deep/Note.md")?;
        vault.write("Deep/Note.md", "# Again\n")?;
        let second = vault.to_trash("Deep/Note.md")?;
        assert_ne!(first.trash_rel, second.trash_rel);
        let listed = vault.trashed()?;
        assert_eq!(listed.len(), 2);
        assert!(listed.iter().all(|t| t.origin == Path::new("Deep/Note.md")));
        vault.restore(&first.trash_rel)?;
        assert_eq!(vault.read("Deep/Note.md")?, "# Note\n");
        Ok(())
    }

    /// A path already taken is refused rather than overwritten, and the trash
    /// keeps the note either way.
    #[test]
    fn a_restore_refuses_a_path_that_is_already_taken() -> Result<()> {
        let (_d, vault) = fixture()?;
        let entry = vault.to_trash("Deep/Note.md")?;
        vault.write("Deep/Note.md", "# Written since\n")?;
        let err = vault
            .restore(&entry.trash_rel)
            .expect_err("a taken path must not be overwritten");
        assert!(err.to_string().contains("already exists"), "{err}");
        assert_eq!(vault.read("Deep/Note.md")?, "# Written since\n");
        assert_eq!(vault.trashed()?.len(), 1);
        Ok(())
    }

    /// Purging one note leaves the others; emptying takes the folder itself.
    #[test]
    fn purge_takes_one_and_empty_takes_all() -> Result<()> {
        let (_d, vault) = fixture()?;
        let a = vault.to_trash("Deep/Note.md")?;
        vault.write("Other.md", "x\n")?;
        let b = vault.to_trash("Other.md")?;
        vault.purge(&a.trash_rel)?;
        let listed = vault.trashed()?;
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].trash_rel, b.trash_rel);
        assert_eq!(vault.empty_trash()?, 1);
        assert!(vault.trashed()?.is_empty());
        assert!(!vault.resolve(trash_rel())?.exists());
        Ok(())
    }

    /// A restore or a purge does not leave a folder behind for every deletion.
    #[test]
    fn an_emptied_stamp_directory_disappears() -> Result<()> {
        let (_d, vault) = fixture()?;
        let entry = vault.to_trash("Deep/Note.md")?;
        vault.restore(&entry.trash_rel)?;
        let root = vault.resolve(trash_rel())?;
        let leftovers = fs::read_dir(&root).map(|d| d.count()).unwrap_or(0);
        assert_eq!(leftovers, 0, "the stamp directory should be pruned");
        Ok(())
    }

    /// The trash is not vault content: it cannot itself be trashed, and a path
    /// outside it cannot be restored.
    #[test]
    fn the_trash_cannot_be_trashed_or_reached_from_outside() -> Result<()> {
        let (_d, vault) = fixture()?;
        let err = vault
            .to_trash(trash_rel().join("1763594412").join("Note.md"))
            .expect_err("the trash is not content");
        assert!(err.to_string().contains("not vault content"), "{err}");
        let err = vault
            .restore("Deep/Note.md")
            .expect_err("a live note is not in the trash");
        assert!(err.to_string().contains("not in the trash"), "{err}");
        Ok(())
    }

    /// A folder is not a note: it is refused rather than moved whole.
    #[test]
    fn a_folder_is_not_something_to_trash() -> Result<()> {
        let (_d, vault) = fixture()?;
        vault.create_dir("Deep/Deeper")?;
        let err = vault.to_trash("Deep").expect_err("a folder is not a note");
        assert!(err.to_string().contains("not a note"), "{err}");
        Ok(())
    }

    /// A stray folder the reader made by hand is listed by its edit time rather
    /// than claiming a deletion time it never had.
    #[test]
    fn a_hand_made_folder_is_not_a_time_it_claims() -> Result<()> {
        let (_d, vault) = fixture()?;
        let root = vault.resolve(trash_rel())?;
        fs::create_dir_all(root.join("not-a-stamp/Hand"))?;
        fs::write(root.join("not-a-stamp/Hand/Note.md"), "# Hand\n")?;
        let listed = vault.trashed()?;
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].origin, PathBuf::from("Hand/Note.md"));
        assert_eq!(listed[0].deleted_at, UNIX_EPOCH);
        vault.restore(&listed[0].trash_rel)?;
        assert_eq!(vault.read("Hand/Note.md")?, "# Hand\n");
        Ok(())
    }
}
