//! The inline dice door (roadmap P7.2): `:roll` / `:reroll`.
//!
//! One command, one line at a time. The cursor stands on a `!r` line; the command
//! rolls the dice **once** and writes the result back into that line as plain text
//! (`!r 1d20+5 → 17 [12, +5]`), the user's standing ruling that dice may mutate the
//! source. The annotation is then the truth every later surface reads — the chip, the
//! `rolls` table, a re-render after a restart — and nothing re-rolls silently: a
//! re-roll is the same command, run again on purpose.
//!
//! The `rolls` row is written beside the edit, not after the save: the roll is an
//! event that happened, and the row is the live cache of the annotation the file now
//! holds. The next re-index of the note replaces the row with one derived from the
//! file, which is what keeps an undo honest — remove the annotation, and the event
//! goes away with it.

use gpui::{Context, Window};
use shale_core::vault::rel_text;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::acts::Roll;

use super::Workspace;

impl Workspace {
    /// `:roll` / `:reroll` and the palette's **Roll the dice line at the caret**.
    /// The caret is the whole argument: the line it stands on is the roll, and a
    /// caret anywhere else is told so rather than rolling something guessed.
    pub(super) fn roll_line(&mut self, _: &Roll, _window: &mut Window, cx: &mut Context<Self>) {
        let Some(editor) = self.pane().active_tab().editor().cloned() else {
            self.say("roll needs an open note", cx);
            return;
        };
        let report = editor.update(cx, |editor, cx| editor.roll_at_caret(cx));
        match report {
            Ok(report) => {
                // The row rides the same pane the edit landed in. A note with no
                // path yet (a fresh unnamed tab) has no key to record under, and
                // the annotation in the buffer is still the receipt.
                if let (Some(db), Some(path)) = (self.db.as_ref(), self.pane().active_tab().path())
                {
                    let ts = SystemTime::now()
                        .duration_since(UNIX_EPOCH)
                        .map(|d| d.as_secs() as i64)
                        .unwrap_or(0);
                    let _ = db.record_roll(
                        &rel_text(path),
                        &report.expr,
                        report.total,
                        &report.dice,
                        ts,
                    );
                }
                self.say(
                    format!(
                        "{} \u{2192} {} [{}]",
                        report.expr, report.total, report.dice
                    ),
                    cx,
                );
            }
            Err(reason) => self.say(format!("not rolled: {reason}"), cx),
        }
        cx.notify();
    }
}
