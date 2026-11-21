//! What the window does when a note takes a picture from outside the vault.
//!
//! The editor does the two things only it can — it has the caret, and it already
//! knows which vault the note came from — and reports here so the window can do
//! the two things only it can: tell the rest of the vault there is a new file in
//! it, and say out loud what happened. A paste that quietly works and a paste
//! that quietly did nothing look the same from inside a note.

use std::path::{Path, PathBuf};

use gpui::Context;

use shale_core::vault::rel_text;

use super::Workspace;

impl Workspace {
    /// A picture landed in the vault and its embed went into the note.
    pub(crate) fn note_captured(&mut self, path: &Path, cx: &mut Context<Self>) {
        // The attachment list is what an editor resolves an embed against and what
        // the graph draws, so a new file has to reach both before the embed the
        // note just took reads as a broken one.
        self.refresh_entries(cx);
        self.say(format!("attached {}", rel_text(path)), cx);
        cx.notify();
    }

    /// A paste that was refused, in the reader's words rather than a shrug: the
    /// key was pressed, and silence reads as a broken key.
    pub(crate) fn capture_refused(&mut self, reason: &str, cx: &mut Context<Self>) {
        self.say(format!("not attached: {reason}"), cx);
        cx.notify();
    }

    /// Files dropped on a note's surface. The pointer chose **which note**; the
    /// caret decides **where in it**, because the caret is the only position a note
    /// has — moving it as a side effect of a drop would be a larger claim than the
    /// drop makes.
    ///
    /// A dropped picture is captured by the same rule a pasted one is, so the vault
    /// has one answer to "where did this file come from and what is it called"
    /// whether it arrived from a file manager or another program's clipboard. A file
    /// the app cannot draw is skipped by count, not silently: the reader dropped it
    /// on purpose and is owed to know it did not land.
    pub(crate) fn attach_dropped(&mut self, pix: usize, paths: &[PathBuf], cx: &mut Context<Self>) {
        // The pane under the pointer, not the pane with the keyboard: a drop that
        // landed on the left half of a split belongs to the left half.
        let Some(editor) = self.panes[pix].active_tab().editor().cloned() else {
            self.capture_refused("the pane under the pointer is not showing a note", cx);
            return;
        };
        if editor.read_with(cx, |editor, _cx| editor.is_read_only()) {
            self.capture_refused(
                "this note is read-only, so the picture has nowhere to go",
                cx,
            );
            return;
        }

        let mut attached: Vec<PathBuf> = Vec::new();
        let mut skipped = 0usize;
        let mut failures: Vec<String> = Vec::new();
        for src in paths {
            let name = src
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            if name.is_empty() || !shale_core::vault::is_image_name(&name) {
                skipped += 1;
                continue;
            }
            let bytes = match std::fs::read(src) {
                Ok(bytes) => bytes,
                Err(err) => {
                    failures.push(format!("{name}: {err}"));
                    continue;
                }
            };
            let ext = Path::new(&name)
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or("")
                .to_lowercase();
            match self.vault.capture(
                &bytes,
                Some(&name),
                &shale_core::attachments::attachments_rel(),
                &ext,
                std::time::SystemTime::now(),
            ) {
                Ok(rel) => {
                    // The editor inserts the embed and reports it back through
                    // `note_captured`, which is where the file list is refreshed.
                    editor.update(cx, |editor, cx| editor.attach_embed(rel.clone(), cx));
                    attached.push(rel);
                }
                Err(err) => failures.push(format!("{name}: {err:#}")),
            }
        }

        // One line telling the whole story, because each capture already said its
        // piece and the status line only keeps the last one.
        let mut parts: Vec<String> = Vec::new();
        match attached.len() {
            0 => {}
            1 => parts.push(format!("attached {}", rel_text(&attached[0]))),
            n => parts.push(format!("attached {n} pictures")),
        }
        if skipped > 0 {
            let files = if skipped == 1 { "file" } else { "files" };
            parts.push(format!(
                "skipped {skipped} {files}: only pictures Shale can draw are attached"
            ));
        }
        parts.extend(failures);
        if !parts.is_empty() {
            self.say(parts.join("; "), cx);
            cx.notify();
        }
    }
}
