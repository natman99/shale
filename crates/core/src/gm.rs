//! The GM toolkit's vault vocabulary (roadmap P7.4).
//!
//! The GM-toolkit rulings put the vocabulary in the vault and the machinery in the
//! app, so this module holds only the two conventions the toolkit needs and the
//! readers that keep them honest:
//!
//! - **The GM screen is a note that says so.** A note whose frontmatter declares
//!   `type: gm-screen` is the screen — the same `type:` vocabulary the statblock
//!   free ride already uses (`type: monster`). Nothing is configured and nothing is
//!   stamped by the app: the note is the declaration.
//! - **The session spine is props, not a subsystem.** One note per session carrying
//!   `session:` (a number, per the timeline ruling — `Session 10` must not sort
//!   before `Session 2`) and, when the vault names a campaign, `campaign:`. The
//!   story-so-far and the party ledger are saved `.shq` files over those notes,
//!   which is why nothing here computes or writes anything *into* them.
//!
//! Both readers scan frontmatter directly rather than asking the index: the index is
//! a cache that can be off, and a door that finds the screen must find it in a vault
//! nobody has indexed yet.

use crate::frontmatter;
use crate::vault::Vault;
use std::path::{Path, PathBuf};

/// The `type:` value that marks a note as the vault's GM screen.
pub const SCREEN_TYPE: &str = "gm-screen";

/// The name of the screen note when the vault does not have one yet.
pub const SCREEN_NAME: &str = "GM Screen";

/// Whether a note's frontmatter declares `type: gm-screen`. The value is compared
/// case-insensitively — a declaration is a statement of intent, and `GM-Screen`
/// means the same screen — while the key stays exactly as authored, like every
/// other prop.
pub fn declares_screen(text: &str) -> bool {
    frontmatter::block(text).is_some_and(|block| {
        block
            .props
            .iter()
            .any(|prop| prop.key == "type" && prop.value.eq_ignore_ascii_case(SCREEN_TYPE))
    })
}

/// The vault's GM screen: the first note in path order that declares
/// `type: gm-screen`. Path order, not mtime, so two windows on one vault give the
/// same answer and a vault with two screens has a *first* rather than a coin flip.
pub fn screen_note(vault: &Vault) -> Option<PathBuf> {
    let mut notes = vault.list_markdown().ok()?;
    notes.sort_by(|a, b| a.path.cmp(&b.path));
    for entry in notes {
        let Ok(text) = vault.read(&entry.path) else {
            continue;
        };
        if declares_screen(&text) {
            return Some(entry.path);
        }
    }
    None
}

/// The body of a screen note born new: the declaration, and the pattern the screen
/// is made of — one `![[query]]` line per question, each drawing its answer under
/// itself and refreshing as the vault changes.
pub fn screen_body(campaign: Option<&str>) -> String {
    let mut out = String::from("---\ntype: gm-screen\n");
    if let Some(campaign) = campaign.filter(|c| !c.trim().is_empty()) {
        out.push_str(&format!("campaign: {}\n", campaign.trim()));
    }
    out.push_str(
        "---\n\n# GM Screen\n\n\
Each `![[query]]` line below asks a saved query and draws its answer here.\n\
Add one line per question — `![[Party]]`, `![[Open hooks]]` — and the screen\n\
refreshes as the vault changes.\n",
    );
    out
}

/// The file name of session `n`: `Session 12`. The folder it lives in is the
/// vault's answer (`[gm] session_folder`), not this module's.
pub fn session_name(n: u32) -> String {
    format!("Session {n}")
}

/// The body of a session note born new: the spine props and a heading. `session:`
/// is written as a bare number so the index infers it as one (the timeline
/// ruling); `campaign:` rides along only when the vault names a campaign — an
/// empty config key must not mint an empty prop.
pub fn session_body(campaign: Option<&str>, n: u32) -> String {
    let mut out = String::from("---\n");
    if let Some(campaign) = campaign.filter(|c| !c.trim().is_empty()) {
        out.push_str(&format!("campaign: {}\n", campaign.trim()));
    }
    out.push_str(&format!("session: {n}\n---\n\n# {}\n", session_name(n)));
    out
}

/// The session number a note carries: its `session:` prop when that parses as a
/// number, else the digits at the end of its file name (`Session 12` → 12). The
/// fallback is for session notes written by hand before the door existed; a note
/// with neither is not a session note.
pub fn session_number(entry_path: &Path, text: &str) -> Option<u32> {
    if let Some(block) = frontmatter::block(text)
        && let Some(value) = block
            .props
            .iter()
            .find(|prop| prop.key == "session")
            .map(|prop| prop.value.trim().to_string())
        && let Ok(n) = value.parse::<u32>()
    {
        return Some(n);
    }
    let stem = entry_path.file_stem()?.to_str()?;
    let digits: &str = stem
        .char_indices()
        .rev()
        .take_while(|(_, c)| c.is_ascii_digit())
        .map(|(i, _)| i)
        .last()
        .map_or("", |i| &stem[i..]);
    digits.parse().ok()
}

/// The highest session number in `folder`, or `None` when the folder holds no
/// session notes. Highest, not newest-on-disk: the number is the spine, and a
/// backfilled `Session 3` written after `Session 12` must not become "tonight".
pub fn latest_session(vault: &Vault, folder: &Path) -> Option<u32> {
    let notes = vault.list_markdown().ok()?;
    notes
        .iter()
        .filter(|entry| entry.path.parent() == Some(folder))
        .filter_map(|entry| {
            let text = vault.read(&entry.path).ok()?;
            session_number(&entry.path, &text)
        })
        .max()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> anyhow::Result<(tempfile::TempDir, Vault)> {
        let dir = tempfile::tempdir()?;
        let vault = Vault::open(dir.path())?;
        Ok((dir, vault))
    }

    /// The declaration is the frontmatter, not the file name: a note called
    /// `GM Screen.md` that says nothing is not the screen, and a note called
    /// `watchboard.md` that says `type: gm-screen` is.
    #[test]
    fn the_screen_is_declared_not_named() -> anyhow::Result<()> {
        let (_d, vault) = fixture()?;
        vault.write(Path::new("GM Screen.md"), "# GM Screen\n")?;
        assert!(screen_note(&vault).is_none());
        vault.write(
            Path::new("watchboard.md"),
            "---\ntype: gm-screen\n---\n# Watchboard\n",
        )?;
        assert_eq!(screen_note(&vault), Some(PathBuf::from("watchboard.md")));
        Ok(())
    }

    /// Two screens is a vault the author should fix, but the door still has a
    /// deterministic answer: the first in path order, every time.
    #[test]
    fn two_screens_have_a_first_by_path_order() -> anyhow::Result<()> {
        let (_d, vault) = fixture()?;
        vault.write(Path::new("b screen.md"), "---\ntype: gm-screen\n---\n")?;
        vault.write(Path::new("a screen.md"), "---\ntype: GM-Screen\n---\n")?;
        assert_eq!(screen_note(&vault), Some(PathBuf::from("a screen.md")));
        Ok(())
    }

    /// A `type:` value that is not the screen's is just a statblock or a note type;
    /// only the exact word marks the screen.
    #[test]
    fn other_types_are_not_the_screen() -> anyhow::Result<()> {
        let (_d, vault) = fixture()?;
        vault.write(Path::new("merrick.md"), "---\ntype: monster\n---\n")?;
        assert!(screen_note(&vault).is_none());
        Ok(())
    }

    /// The starter body declares the screen and shows the embed pattern, so the
    /// first `:gm-screen` teaches its own next step.
    #[test]
    fn the_starter_screen_declares_itself() {
        let body = screen_body(Some("Curse of Strahd"));
        assert!(declares_screen(&body));
        assert!(body.contains("campaign: Curse of Strahd"));
        assert!(body.contains("![[query]]"));
        // An empty campaign mints no empty prop.
        let plain = screen_body(Some("   "));
        assert!(!plain.contains("campaign:"));
    }

    /// The spine props: `session:` as a bare number (the timeline ruling) and
    /// `campaign:` only when named.
    #[test]
    fn a_session_note_is_born_with_its_props() {
        let body = session_body(Some("Curse of Strahd"), 12);
        assert!(body.starts_with("---\ncampaign: Curse of Strahd\nsession: 12\n---"));
        assert!(body.contains("# Session 12"));
        assert!(!session_body(None, 3).contains("campaign:"));
    }

    /// The number comes from the prop when there is one, and from the file name
    /// when a hand-written note has no frontmatter — but the prop wins, because
    /// the file name is a label and the prop is the spine.
    #[test]
    fn the_session_number_prefers_the_prop() {
        let with_prop = session_number(
            Path::new("sessions/Session 12.md"),
            "---\nsession: 7\n---\n# Session 12\n",
        );
        assert_eq!(with_prop, Some(7));
        let by_name = session_number(Path::new("sessions/Session 12.md"), "# hand-written\n");
        assert_eq!(by_name, Some(12));
        assert_eq!(
            session_number(Path::new("sessions/prep.md"), "# prep\n"),
            None
        );
    }

    /// "Tonight" is the highest number, not the newest file: a backfilled
    /// `Session 3` must not become the latest when `Session 12` exists.
    #[test]
    fn the_latest_session_is_the_highest_number() -> anyhow::Result<()> {
        let (_d, vault) = fixture()?;
        vault.write(Path::new("sessions/Session 3.md"), "---\nsession: 3\n---\n")?;
        vault.write(
            Path::new("sessions/Session 12.md"),
            "---\nsession: 12\n---\n",
        )?;
        // A session note outside the folder is not tonight's candidate.
        vault.write(Path::new("Session 99.md"), "---\nsession: 99\n---\n")?;
        assert_eq!(latest_session(&vault, Path::new("sessions")), Some(12));
        assert_eq!(latest_session(&vault, Path::new("nowhere")), None);
        Ok(())
    }
}
