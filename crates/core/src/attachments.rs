//! Attachments: the files a note shows rather than says.
//!
//! A note embeds one with `![[name.png]]` and the renderer draws it
//! ([`crate::markdown::line_image_embed`]); this module is the other half — the
//! moment bytes arrive from somewhere outside the vault (the clipboard, a drop
//! from a file manager) and have to become a file the vault owns.
//!
//! The name is the interesting part. A captured file has no name of its own —
//! an image on the clipboard is bytes — and a name invented on the spot has to
//! survive being looked at a year later, sitting in one folder with every other
//! picture the vault has ever swallowed. So the name leads with **the moment it
//! arrived** and ends with **the part a reader recognises**:
//!
//! ```text
//! attachments/2026-11-19-2245-map-of-the-keep.png
//! attachments/2026-11-19-2245-map-of-the-keep-2.png   the same thing, captured again
//! attachments/2026-11-19-2245-a91f3c7e.png            the source had no usable name
//! ```
//!
//! That is the shape ruled in `brainstorm.md` (sortable, collision-free). The
//! suffix only ever appears on a collision, so the ordinary case stays the
//! ordinary name.
//!
//! Nothing here knows about clipboards or windows: [`Vault::capture`] takes
//! bytes and a suggested name, which is also what makes it testable — a headless
//! test cannot put a picture on the system clipboard, but it can hand over a
//! byte buffer.

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Result, bail};

use crate::vault::{Vault, checked_rel, guard_unprotected, is_image_name, rel_text};

/// The folder captured attachments go to when the vault says nothing.
#[must_use]
pub fn attachments_rel() -> PathBuf {
    Path::new("attachments").to_path_buf()
}

/// How much of a source name is kept. A name is allowed to be long; a captured
/// name is read in a file tree and in an embed, and the part past here is the
/// part nobody was going to read anyway.
const MAX_STEM: usize = 40;

/// The name a capture lands on: `YYYY-MM-DD-HHMM-<stem>.<ext>`, in UTC so the
/// same capture names the same file in every timezone.
///
/// `original` is whatever the source called the file — a dropped file's name, or
/// nothing at all for a clipboard image. Its stem is kept when it survives being
/// made safe (see [`safe_stem`]) and replaced with a hash of the bytes when it
/// does not, because a name that reads as nothing is worse than one that reads
/// as opaque.
#[must_use]
pub fn capture_name(
    original: Option<&str>,
    fallback_ext: &str,
    when: SystemTime,
    bytes: &[u8],
) -> String {
    let stamp = stamp(when);
    let kept = original.and_then(safe_stem);
    // Eight hex digits, taken from the top of the digest: FNV-1a's multiply
    // pushes the spread upward, so the high half is the half worth keeping.
    let stem = kept.unwrap_or_else(|| format!("{:08x}", (fnv(bytes) >> 32) as u32));

    // The extension comes from the source when the source has one the app can
    // show; otherwise the caller says what the bytes are (a clipboard hands over
    // a format, not a filename).
    let ext = original
        .filter(|name| is_image_name(name))
        .and_then(|name| name.rsplit_once('.'))
        .map(|(_, ext)| ext.to_ascii_lowercase())
        .unwrap_or_else(|| {
            let given = fallback_ext.trim_start_matches('.').to_ascii_lowercase();
            if given.is_empty() {
                "png".to_string()
            } else {
                given
            }
        });

    format!("{stamp}-{stem}.{ext}")
}

/// The part of a source name worth keeping, or `None` when there is nothing
/// worth keeping. Path separators, leading dots and any character the vault
/// refuses in a name are cut rather than escaped: the result has to be a name a
/// reader can type back, not a name that survives by becoming unreadable.
fn safe_stem(original: &str) -> Option<String> {
    let name = Path::new(original)
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let stem = name
        .rsplit_once('.')
        .filter(|(before, _)| !before.is_empty() && is_image_name(name.as_str()))
        .map(|(before, _)| before)
        .unwrap_or(&name);

    let mut kept = String::new();
    let mut last_was_dash = true; // a leading dash is trimmed the same way a trailing one is
    for ch in stem.chars() {
        if ch.is_alphanumeric() {
            kept.push(ch);
            last_was_dash = false;
        } else if !last_was_dash {
            kept.push('-');
            last_was_dash = true;
        }
    }
    while kept.ends_with('-') {
        kept.pop();
    }
    if kept.is_empty() {
        return None;
    }
    Some(kept.chars().take(MAX_STEM).collect())
}

/// A short, stable digest for the no-name case. Not a checksum of anything and
/// not a content address — just enough that the same picture captured twice
/// without a name lands on the same base name, and two different pictures do
/// not. FNV-1a: six lines, no dependency.
fn fnv(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x100_0000_01b3);
    }
    hash
}

/// `YYYY-MM-DD-HHMM` from a system time, computed from the epoch rather than
/// through a date crate: the vault's own timestamps are already this arithmetic
/// ([`crate::trash`]), and a captured name has to sort with them.
fn stamp(when: SystemTime) -> String {
    let secs = when
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;
    let (hour, minute) = (rem / 3_600, (rem % 3_600) / 60);

    // Days from the civil calendar's epoch, inverted by the usual 400/100/4 cycle.
    let z = days + 719_468;
    let era = (if z >= 0 { z } else { z - 146_096 }) / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!("{y:04}-{m:02}-{d:02}-{hour:02}{minute:02}")
}

impl Vault {
    /// Turn bytes from outside the vault into a file the vault owns, and return
    /// the vault-relative path it landed on.
    ///
    /// The name is chosen by [`capture_name`] and then made unique: an
    /// attachment is **never written over**, because the file already there is
    /// embedded in some note the reader is not looking at, and replacing it
    /// would edit that note without editing its text.
    ///
    /// `folder` is where the vault keeps attachments — [`attachments_rel`] by
    /// default, or a per-vault answer the app passes in. It is checked like any
    /// other name the app types: it cannot be empty, and it cannot reach into a
    /// dot-folder.
    pub fn capture(
        &self,
        bytes: &[u8],
        original: Option<&str>,
        folder: &Path,
        fallback_ext: &str,
        when: SystemTime,
    ) -> Result<PathBuf> {
        if bytes.is_empty() {
            bail!("there is nothing to attach");
        }
        let folder = checked_rel(folder)?;

        let name = capture_name(original, fallback_ext, when, bytes);
        let rel = self.unique_attachment(&folder, &name)?;
        // Guarded on the whole path rather than on the folder and the name
        // separately: a dot-folder anywhere in it — given as the folder or left
        // in a source name — is refused here, which is one rule instead of two
        // that have to agree.
        guard_unprotected(&rel)?;

        let dest = self.resolve(&rel)?;
        crate::atomic::write_bytes(&dest, bytes)?;
        Ok(rel)
    }

    /// The first of `name`, `name-2`, `name-3`… under `folder` that the vault is
    /// not already using. The suffix goes before the extension so the folder
    /// still sorts by the moment at the front of the name.
    fn unique_attachment(&self, folder: &Path, name: &str) -> Result<PathBuf> {
        let (stem, ext) = name.rsplit_once('.').unwrap_or((name, ""));
        for n in 1.. {
            let candidate = if n == 1 {
                name.to_string()
            } else {
                format!("{stem}-{n}.{ext}")
            };
            let rel = folder.join(&candidate);
            if !self.resolve(&rel)?.exists() {
                return Ok(rel);
            }
        }
        unreachable!("the search returns on the first free name")
    }
}

/// The path a note's embed text should carry for an attachment at `rel`.
///
/// An embed is typed, so it is spelled with `/` on every platform — the same
/// reason the link resolver's keys are ([`rel_text`]).
#[must_use]
pub fn embed_text(rel: &Path) -> String {
    format!("![[{}]]", rel_text(rel))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn vault() -> (tempfile::TempDir, Vault) {
        let dir = tempfile::tempdir().unwrap();
        let vault = Vault::open(dir.path()).unwrap();
        (dir, vault)
    }

    /// A fixed moment: 2026-11-19 22:45 UTC.
    fn moment() -> SystemTime {
        UNIX_EPOCH + Duration::from_secs(1_795_128_300)
    }

    const PNG: &[u8] = b"\x89PNG\r\n\x1a\n fake but long enough";

    #[test]
    fn a_captured_file_lands_under_the_attachment_folder() {
        let (_dir, vault) = vault();
        let rel = vault
            .capture(PNG, Some("map.png"), &attachments_rel(), "png", moment())
            .unwrap();
        assert_eq!(
            rel,
            Path::new("attachments").join("2026-11-19-2245-map.png")
        );
        assert!(
            vault.resolve(&rel).unwrap().is_file(),
            "and the file is really there"
        );
    }

    #[test]
    fn the_name_leads_with_the_moment_so_the_folder_sorts() {
        let earlier = capture_name(Some("map.png"), "png", moment(), PNG);
        let later = capture_name(
            Some("keep.png"),
            "png",
            moment() + Duration::from_secs(60),
            PNG,
        );
        assert_eq!(earlier, "2026-11-19-2245-map.png");
        assert_eq!(later, "2026-11-19-2246-keep.png");
        assert!(
            earlier < later,
            "the folder's own sort order is arrival order"
        );
    }

    #[test]
    fn a_second_capture_of_the_same_name_is_a_second_file() {
        let (_dir, vault) = vault();
        let first = vault
            .capture(PNG, Some("map.png"), &attachments_rel(), "png", moment())
            .unwrap();
        let second = vault
            .capture(
                b"different bytes entirely",
                Some("map.png"),
                &attachments_rel(),
                "png",
                moment(),
            )
            .unwrap();
        assert_ne!(
            first, second,
            "the same name at the same minute is two files"
        );
        assert_eq!(
            second.file_name().unwrap().to_str().unwrap(),
            "2026-11-19-2245-map-2.png"
        );
        assert_eq!(
            std::fs::read(vault.resolve(&first).unwrap()).unwrap(),
            PNG,
            "and the first one was not written over"
        );
    }

    #[test]
    fn a_source_with_no_usable_name_is_named_for_what_it_is() {
        let (_dir, vault) = vault();
        let rel = vault
            .capture(PNG, None, &attachments_rel(), "png", moment())
            .unwrap();
        let name = rel.file_name().unwrap().to_str().unwrap();
        assert!(
            name.starts_with("2026-11-19-2245-"),
            "the moment still leads: {name}"
        );
        assert!(name.ends_with(".png"), "and it is still a picture: {name}");
        assert_ne!(
            name, "2026-11-19-2245-.png",
            "the hole is filled, not left blank"
        );

        let same = vault
            .capture(PNG, Some(""), &attachments_rel(), "png", moment())
            .unwrap();
        let base = rel.file_name().unwrap().to_str().unwrap().to_string();
        assert_eq!(
            same.file_name().unwrap().to_str().unwrap(),
            base.replacen(".png", "-2.png", 1),
            "the same bytes with no name share a base name, so the suffix does the counting"
        );

        let other = vault
            .capture(
                b"an entirely different picture",
                None,
                &attachments_rel(),
                "png",
                moment(),
            )
            .unwrap();
        let other_name = other.file_name().unwrap().to_str().unwrap().to_string();
        let stem = base.trim_end_matches(".png");
        assert!(
            !other_name.starts_with(stem),
            "a different picture is named for itself, not counted onto the first: {other_name} vs {base}"
        );
    }

    #[test]
    fn a_path_hidden_in_a_name_cannot_escape_the_folder() {
        let (_dir, vault) = vault();
        for hostile in [
            "../../Deep/evil.png",
            "/etc/passwd.png",
            "..",
            ".hidden",
            "a\\b.png",
        ] {
            let rel = vault
                .capture(PNG, Some(hostile), &attachments_rel(), "png", moment())
                .unwrap();
            assert_eq!(
                rel.parent(),
                Some(Path::new("attachments")),
                "{hostile} stayed put: {rel:?}"
            );
            let name = rel.file_name().unwrap().to_str().unwrap();
            assert!(
                !name.contains('/') && !name.contains('\\'),
                "{hostile} left a separator in {name}"
            );
        }
    }

    #[test]
    fn the_folder_is_made_when_it_is_not_there() {
        let (_dir, vault) = vault();
        let rel = vault
            .capture(
                PNG,
                Some("map.png"),
                Path::new("assets/pictures"),
                "png",
                moment(),
            )
            .unwrap();
        assert!(rel.starts_with("assets/pictures"));
        assert!(vault.resolve(&rel).unwrap().is_file());
    }

    #[test]
    fn the_bytes_come_back_exactly_as_they_went() {
        let (_dir, vault) = vault();
        let bytes: Vec<u8> = (0..=255u8).cycle().take(5_000).collect();
        let rel = vault
            .capture(
                &bytes,
                Some("ramp.png"),
                &attachments_rel(),
                "png",
                moment(),
            )
            .unwrap();
        assert_eq!(std::fs::read(vault.resolve(&rel).unwrap()).unwrap(), bytes);
    }

    #[test]
    fn the_extension_comes_from_the_bytes_when_the_name_has_none() {
        let (_dir, vault) = vault();
        let rel = vault
            .capture(PNG, Some("screenshot"), &attachments_rel(), "jpg", moment())
            .unwrap();
        assert!(
            rel.file_name().unwrap().to_str().unwrap().ends_with(".jpg"),
            "a clipboard hands over a format, not a filename: {rel:?}"
        );
    }

    #[test]
    fn nothing_is_written_for_nothing() {
        let (_dir, vault) = vault();
        assert!(
            vault
                .capture(&[], Some("empty.png"), &attachments_rel(), "png", moment())
                .is_err()
        );
        assert!(
            !vault.resolve(attachments_rel()).unwrap().exists(),
            "and no folder was made for it"
        );
    }

    #[test]
    fn the_attachment_folder_cannot_be_a_dot_folder() {
        let (_dir, vault) = vault();
        assert!(
            vault
                .capture(
                    PNG,
                    Some("map.png"),
                    Path::new(".shale/attachments"),
                    "png",
                    moment()
                )
                .is_err()
        );
        assert!(
            vault
                .capture(PNG, Some("map.png"), Path::new(""), "png", moment())
                .is_err()
        );
    }

    #[test]
    fn an_embed_is_spelled_with_slashes_on_every_platform() {
        assert_eq!(
            embed_text(Path::new("assets/pictures/map.png")),
            "![[assets/pictures/map.png]]"
        );
    }
}
