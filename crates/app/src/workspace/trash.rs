//! The trash's doors in the app: the sidebar view, the strip's `enter`, the
//! `:trash` command line, and the picker that names which note.
//!
//! The rules themselves — what moves where, what a restore refuses, what the
//! folder looks like — live in `shale_core::trash`; this module is only the part
//! that needs a window. Two of the three verbs are destructive in the ordinary
//! sense (a restore moves a file back, which nothing protects against), and one
//! is destructive in the final sense: purging and emptying are the only unlink
//! left once a note is in the trash. Those two ask for the word `yes`, the same
//! answer a delete asks for, because the app's rule is that the irreversible
//! thing is confirmed rather than undone later.
//!
//! The picker is the door for naming a note. Typing a name into `:trash restore`
//! seeds the same picker rather than matching the name itself, so a half-remembered
//! name still finds its row and two deletions of the same path stay two rows.

use std::path::Path;
use std::rc::Rc;

use gpui::{Context, Window};
use shale_core::trash::TrashedNote;
use shale_core::vault::rel_text;

use super::Workspace;
use super::open::PickerTarget;
use super::prompt;
use crate::acts::{SidebarPurge, TrashEmpty, TrashPurge, TrashRestore, TrashShow};
use crate::picker::{PickerItem, RowSource};
use crate::sidebar::{self, View};

/// What the picker's rows say about one trashed note: the path it came from, and
/// the moment it went in — the only thing that tells two deletions of the same
/// path apart.
fn trashed_item(item: &TrashedNote) -> PickerItem {
    PickerItem {
        label: rel_text(&item.origin).into(),
        detail: sidebar::when(item.deleted_at).into(),
        detail_ranges: Vec::new(),
        search: rel_text(&item.origin).into(),
    }
}

impl Workspace {
    /// The palette row and `:trash`: the strip, showing the trash view.
    pub(crate) fn show_trash(
        &mut self,
        _: &TrashShow,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.show_sidebar_view(View::Trash, cx);
    }

    /// `:trash restore` and its palette row: name the note, and it comes back.
    pub(crate) fn trash_restore_picker(
        &mut self,
        seed: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_trash_picker("Restore a note from the trash", seed, false, window, cx);
    }

    /// The palette row for restore: the picker, with nothing seeded.
    pub(crate) fn trash_restore_action(
        &mut self,
        _: &TrashRestore,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.trash_restore_picker("", window, cx);
    }

    /// The palette row for purge.
    pub(crate) fn trash_purge_action(
        &mut self,
        _: &TrashPurge,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.trash_purge_picker("", window, cx);
    }

    /// `:trash purge` and its palette row: name the note, and it is gone for good
    /// (after the word `yes`).
    pub(crate) fn trash_purge_picker(
        &mut self,
        seed: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_trash_picker("Purge a note from the trash", seed, true, window, cx);
    }

    /// One picker for both, because the rows are the same list and the only
    /// difference is what choosing one means. `purge` picks the target variant.
    fn open_trash_picker(
        &mut self,
        label: &str,
        seed: &str,
        purge: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let items = match self.vault.trashed() {
            Ok(items) => Rc::new(items),
            Err(err) => {
                self.say(format!("{err}"), cx);
                return;
            }
        };
        if items.is_empty() {
            // Nothing to name: say the fact rather than open a field with no rows.
            self.say("nothing is in the trash", cx);
            return;
        }
        let label = label.to_string();
        let source: RowSource<PickerTarget> = Rc::new(move |query: &str| {
            let query = query.trim();
            let hit =
                |needle: &str| query.is_empty() || shale_core::fuzzy_match(query, needle).is_some();
            items
                .iter()
                .filter(|item| hit(&rel_text(&item.origin)))
                .map(|item| {
                    let target = if purge {
                        PickerTarget::Purge(item.trash_rel.clone())
                    } else {
                        PickerTarget::Restore(item.trash_rel.clone())
                    };
                    (trashed_item(item), target)
                })
                .collect()
        });
        self.open_sourced_picker(&label, source, seed, window, cx);
    }

    /// The strip's `enter` on a trash row, and the picker's answer: the note moves
    /// back to the path the trash is spelling, and everything that was told the
    /// note is gone is told it is here again.
    ///
    /// The links need no repair. A note in the trash left them alone — they were
    /// ghosts, and a ghost is the index's honest answer to a name with no file —
    /// so restoring is a re-appearance rather than a rename: the note is indexed,
    /// the tree and the graph take their rows back, and the notes that link it are
    /// not touched at all.
    pub(crate) fn restore_trashed(&mut self, at: &Path, cx: &mut Context<Self>) {
        let origin = match self.vault.restore(at) {
            Ok(origin) => origin,
            Err(err) => {
                // The common one is a path that has been taken since; the vault
                // says which, and the note stays where it is.
                self.say(format!("{err}"), cx);
                cx.notify();
                return;
            }
        };
        self.resign();
        self.refresh_entries(cx);
        self.index_saved(&origin);
        self.refresh_link_names(cx);
        if let Ok(text) = self.vault.read(&origin) {
            self.graph_note_saved(&origin, &text);
        }
        self.refresh_graph(cx);
        self.tree_selection = Some(origin.clone());
        self.say(format!("restored {}", rel_text(&origin)), cx);
        cx.notify();
    }

    /// A picker row that purges: the word `yes` first, because this is the unlink.
    pub(crate) fn confirm_purge(&mut self, at: &Path, window: &mut Window, cx: &mut Context<Self>) {
        let label = format!(r#"Purge {} for good? Type "yes""#, rel_text(at));
        self.open_prompt(
            prompt::PromptKind::PurgeTrash(at.to_path_buf()),
            &label,
            "",
            window,
            cx,
        );
    }

    /// `:trash empty` and its palette row: the word `yes` first, for the same reason.
    pub(crate) fn trash_empty(
        &mut self,
        _: &TrashEmpty,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match self.vault.trashed() {
            Ok(items) if items.is_empty() => {
                self.say("the trash is already empty", cx);
            }
            Err(err) => self.say(format!("{err}"), cx),
            Ok(items) => {
                let label = format!(
                    "Empty the trash: {} gone for good. Type \"yes\"",
                    if items.len() == 1 {
                        "1 note".to_string()
                    } else {
                        format!("{} notes", items.len())
                    }
                );
                self.open_prompt(prompt::PromptKind::EmptyTrash, &label, "", window, cx);
            }
        }
    }

    /// The answer to a purge: the unlink itself, and the status that names the
    /// note by the path it came from rather than by its place in the trash.
    pub(crate) fn purge_trashed(&mut self, at: &Path, cx: &mut Context<Self>) {
        match self.vault.purge(at) {
            Ok(()) => {
                // Named by where it came from: the reader knows `Note.md`, not the
                // second-stamp folder it was sitting in.
                let origin = shale_core::trash::origin_of(at).unwrap_or_else(|| at.to_path_buf());
                self.say(format!("purged {} for good", rel_text(&origin)), cx);
            }
            Err(err) => self.say(format!("{err}"), cx),
        }
        cx.notify();
    }

    /// The answer to emptying the trash: how many notes went, said even when the
    /// answer was none.
    pub(crate) fn empty_trash_now(&mut self, cx: &mut Context<Self>) {
        match self.vault.empty_trash() {
            Ok(0) => self.say("the trash is already empty", cx),
            Ok(n) => {
                let gone = if n == 1 {
                    "1 note".to_string()
                } else {
                    format!("{n} notes")
                };
                self.say(format!("emptied the trash: {gone} gone"), cx);
            }
            Err(err) => self.say(format!("{err}"), cx),
        }
        cx.notify();
    }

    /// The strip's `shift-d` on a trash row: purge the note under the selection,
    /// after the same word `yes`. The tree's key for the same job, in the one view
    /// where it means something different — and it can only mean that, because a
    /// note in the trash is already out of the vault.
    pub(crate) fn purge_selected_trash(
        &mut self,
        _: &SidebarPurge,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.sidebar_view != View::Trash {
            return;
        }
        let Some(key) = self.sidebar_selection else {
            return;
        };
        let Some(sidebar::Act::Restore(at)) = self
            .sidebar_rows
            .iter()
            .find(|row| row.key == key)
            .map(|row| row.act.clone())
        else {
            return;
        };
        self.confirm_purge(&at, window, cx);
    }
}
