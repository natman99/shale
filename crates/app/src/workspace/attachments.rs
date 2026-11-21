//! What the window does when a note takes a picture from outside the vault.
//!
//! The editor does the two things only it can — it has the caret, and it already
//! knows which vault the note came from — and reports here so the window can do
//! the two things only it can: tell the rest of the vault there is a new file in
//! it, and say out loud what happened. A paste that quietly works and a paste
//! that quietly did nothing look the same from inside a note.

use std::path::Path;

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
}
