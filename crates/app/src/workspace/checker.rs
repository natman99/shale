//! The window's half of the spell and grammar checker (roadmap P0.6).
//!
//! The window never checks anything itself: it hands the server the note on screen,
//! keeps the note current as the buffer changes, and turns the answers into wavy
//! underlines, the count the status bar shows, and the rows of the one popup that
//! can be up. The protocol lives in [`crate::lsp`]; this module is only what the
//! window does with it.
//!
//! A descendant of `workspace`, so it reaches `Workspace`'s private state
//! (`spell`, `checker_notes`, `_spell_events`) directly; the methods the other
//! descendants call are `pub(super)`.

use std::path::Path;

use crate::lsp::{Diagnostic, Spell, absolute};
use gpui::{Context, Entity};

use super::Workspace;

impl Workspace {
    /// Tell the checker which note the editor now holds. It keeps one document
    /// open at a time, so this replaces whatever it was last looking at. The path
    /// is vault-relative here and absolute by the time it becomes a URI, which is
    /// what the server matches its answers back to.
    pub(super) fn checker_opened(&mut self, path: &Path, text: &str, cx: &mut Context<Self>) {
        let Some(spell) = self.spell.clone() else {
            return;
        };
        let path = absolute(self.vault.root(), path);
        spell.update(cx, |spell, cx| spell.open(&path, text, cx));
    }

    /// The editor no longer holds a note, so the checker has nothing to say.
    pub(super) fn checker_closed(&mut self, cx: &mut Context<Self>) {
        let Some(spell) = self.spell.clone() else {
            return;
        };
        spell.update(cx, |spell, cx| spell.close(cx));
    }

    /// The buffer changed, so the checker's copy of the note is out of date. It
    /// debounces, which is what keeps typing a word at one request per word
    /// rather than one per character.
    pub(super) fn send_note_to_checker(&mut self, cx: &mut Context<Self>) {
        // The drawn underlines follow the text the moment it moves, whatever
        // the checker is doing: it answers a debounce later, and until it does
        // the old notes are what the frame draws. Whether one is even running
        // is beside the point — a note handed over by a test hook or left over
        // from before `:harper off` has to stay on its words all the same.
        self.sync_checker_notes(cx);
        let Some(spell) = self.spell.clone() else {
            return;
        };
        let Some(editor) = self.editor().cloned() else {
            // The graph tab is on screen: there is no buffer for the checker to have
            // a stale copy of.
            return;
        };
        // The caret's buffer, not the tab's: while the caret is inside an embed that is
        // the document the checker is holding, and sending it the host's text would
        // check a note nobody is typing into.
        let text = editor.read_with(cx, |editor, _cx| editor.caret_text());
        spell.update(cx, |spell, cx| spell.changed(&text, cx));
    }

    /// The checker answered. Its notes become the editor's wavy underlines and
    /// the number the status bar shows, so the user can tell "no notes" from
    /// "not finished yet"; they also refresh a popup that is already up, whose
    /// rows are the checker's own offers.
    pub(super) fn show_checker_notes(&mut self, spell: Entity<Spell>, cx: &mut Context<Self>) {
        let notes: Vec<Diagnostic> = spell.read(cx).diagnostics().to_vec();
        // A publish places its notes in the text the server was sent, which is
        // older than the buffer whenever the user kept typing while the answer
        // was on its way — that text is what the re-place starts from. Notes
        // that have not changed are already sitting at offsets synced to the
        // buffer (a notify from a fixes answer, say), and their anchor text
        // stays where the last sync left it.
        if notes != self.checker_notes {
            self.notes_text = spell.read(cx).sent_text().to_string();
        }
        self.show_notes(notes, cx);
    }

    /// Put a fresh set of notes on the open note: the underlines, the count, and
    /// the rows of a popup that is up. The notes arrive placed against
    /// [`Self::notes_text`], which the caller sets first.
    pub(super) fn show_notes(&mut self, notes: Vec<Diagnostic>, cx: &mut Context<Self>) {
        self.checker_notes = notes;
        self.sync_checker_notes(cx);
        self.refresh_popup_rows(cx);
        cx.notify();
    }

    /// Re-place the current notes onto the buffer the caret is in and hand the
    /// editor the offsets to draw. Without this the notes keep the byte offsets
    /// of the text they were placed in, and every edit slides the whole note
    /// out from under them: the squiggles stay put while their words move, so
    /// one keystroke near the top of a page moves every underline below it.
    fn sync_checker_notes(&mut self, cx: &mut Context<Self>) {
        let Some(editor) = self.editor().cloned() else {
            return;
        };
        let text = editor.read_with(cx, |editor, _cx| editor.caret_text());
        if self.notes_text != text {
            self.checker_notes = shift_notes(&self.checker_notes, &self.notes_text, &text);
            self.notes_text = text;
        }
        let marks: Vec<(usize, usize)> = self
            .checker_notes
            .iter()
            .map(|note| (note.start, note.end))
            .collect();
        editor.update(cx, |editor, cx| editor.set_marks(marks, cx));
    }

    /// Start or stop the spell and grammar checker, whatever the config asked for
    /// at startup (`:harper on|off`).
    ///
    /// Turning it off drops the checker entity, whose `Drop` ends the server
    /// process, and with it the underlines and any panel about one of them.
    /// Turning it on starts the server the config names and hands it the note that
    /// is open; a server that is not installed is reported the way a missing one is
    /// at startup — a missing feature rather than a broken editor. The note waits
    /// for the server's handshake, so it is checked whether the handshake wins the
    /// race or the note does.
    pub(super) fn set_checker(&mut self, on: bool, cx: &mut Context<Self>) {
        if self.spell.is_some() == on {
            self.say(
                if on {
                    "the spellchecker is already on"
                } else {
                    "the spellchecker is already off"
                },
                cx,
            );
            cx.notify();
            return;
        }
        if on {
            match Spell::start(&self.config.spellcheck, cx) {
                Ok(spell) => {
                    let events =
                        cx.observe(&spell, |ws, spell, cx| ws.show_checker_notes(spell, cx));
                    self._spell_events = Some(events);
                    self.spell = Some(spell);
                    self.say("spellcheck on", cx);
                    // This server has never seen the note on screen. Handing it
                    // over in the same breath as starting the server is safe only
                    // because the checker stages the open until its handshake is
                    // answered: a `didOpen` the server reads while it is still
                    // starting is one it throws away, and the note is then never
                    // checked (`:harper on` used to leave exactly that).
                    if let Some(path) = self.note().clone()
                        && let Some(editor) = self.editor().cloned()
                    {
                        let text = editor.read_with(cx, |editor, _cx| editor.text());
                        self.checker_opened(&path, &text, cx);
                    }
                }
                Err(err) => {
                    tracing::warn!("no spellcheck: {err:#}");
                    self.say(format!("{err:#}"), cx);
                }
            }
        } else {
            self._spell_events = None;
            self.spell = None;
            // A panel about a word the checker no longer has anything to say about
            // has nothing left to show.
            self.drop_popup(cx);
            self.show_notes(Vec::new(), cx);
            self.say("spellcheck off", cx);
        }
        cx.notify();
    }
}

/// Re-place the checker's notes from `old` text onto `new` text.
///
/// The two texts are compared from both ends: everything before the first
/// difference and after the last one is the same text, so a note outside the
/// changed span keeps its word — notes above the span untouched, notes below it
/// shifted by the span's growth or shrinkage. A note the span touches is
/// dropped: the edit landed inside the flagged text, and the checker's next
/// publish (debounced, a few hundred ms away) re-flags whatever the word has
/// become. Keeping a squiggle over text the user is mid-editing is the same
/// lie the unshifted offsets were, one word smaller.
fn shift_notes(notes: &[Diagnostic], old: &str, new: &str) -> Vec<Diagnostic> {
    if old == new {
        return notes.to_vec();
    }
    let prefix = old
        .bytes()
        .zip(new.bytes())
        .take_while(|(a, b)| a == b)
        .count();
    // Bounded by the slices past the prefix, so the two ends can never overlap.
    let suffix = old[prefix..]
        .bytes()
        .rev()
        .zip(new[prefix..].bytes().rev())
        .take_while(|(a, b)| a == b)
        .count();
    let old_end = old.len() - suffix;
    let delta = new.len() as isize - old.len() as isize;
    notes
        .iter()
        .filter_map(|note| {
            let mut note = note.clone();
            if note.end > prefix && note.start < old_end {
                return None;
            }
            if note.start >= old_end {
                note.start = note.start.saturating_add_signed(delta);
                note.end = note.end.saturating_add_signed(delta);
            }
            (note.start < note.end).then_some(note)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A note on the flagged word, the shape Harper sends for a spelling.
    fn note(text: &str, word: &str) -> Diagnostic {
        let at = text.find(word).unwrap();
        Diagnostic {
            start: at,
            end: at + word.len(),
            message: format!("Did you mean to spell `{word}` this way?"),
            code: "SpellCheck".to_string(),
        }
    }

    /// The flagged word sits on a line **below** the edit site. A test whose
    /// interesting range is at offset 0 cannot see drift: the whole point is
    /// that text above the note moved and the note has to follow it.
    #[test]
    fn a_note_below_an_insert_follows_the_text() {
        let old = "first line\nsecond line has wrogn words\n";
        let new = "XY first line\nsecond line has wrogn words\n";
        let found = shift_notes(&[note(old, "wrogn")], old, new);
        assert_eq!(found.len(), 1);
        let at = new.find("wrogn").unwrap();
        assert_eq!(
            (found[0].start, found[0].end),
            (at, at + 5),
            "the squiggle stays on its word, not at the old byte offsets"
        );
    }

    #[test]
    fn a_note_above_an_insert_stays_put() {
        let old = "wrogn first\nsecond line\n";
        let new = "wrogn first\nsecond XY line\n";
        let found = shift_notes(&[note(old, "wrogn")], old, new);
        assert_eq!(found.len(), 1);
        assert_eq!(&new[found[0].start..found[0].end], "wrogn");
    }

    #[test]
    fn a_deletion_pulls_later_notes_back() {
        let old = "one two three\nfour wrogn five\n";
        let new = "one \nfour wrogn five\n";
        let found = shift_notes(&[note(old, "wrogn")], old, new);
        assert_eq!(found.len(), 1);
        let at = new.find("wrogn").unwrap();
        assert_eq!((found[0].start, found[0].end), (at, at + 5));
    }

    /// The edit landed inside the flagged word itself. The note goes — the
    /// next publish re-flags whatever the word has become — while notes the
    /// edit did not touch survive on their own words.
    #[test]
    fn a_note_the_edit_lands_inside_is_dropped() {
        let old = "wrogn first\nsecond line\n";
        let new = "wr o gn first\nsecond line\n";
        let mut notes = vec![note(old, "wrogn")];
        let below = note(old, "second");
        notes.push(below);
        let found = shift_notes(&notes, old, new);
        assert_eq!(found.len(), 1, "the edited word's note goes");
        let at = new.find("second").unwrap();
        assert_eq!((found[0].start, found[0].end), (at, at + 6));
    }

    #[test]
    fn unchanged_text_moves_nothing() {
        let text = "second line has wrogn words\n";
        let found = shift_notes(&[note(text, "wrogn")], text, text);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].start, text.find("wrogn").unwrap());
    }
}
