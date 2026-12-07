//! The insert verbs (roadmap P7.3 M5, the 2026-11-13 ruling at `todo.md:15`):
//! `:callout [type]`, `:table [cols]`, and the frontmatter half of `:props`.
//!
//! All three are ordinary buffer edits through `Editor::apply_edits` — one undo
//! step, dirty dot, autosave all ride, exactly like the generated table (M4).
//! The caret is the argument: the block lands where the reader stands, and the
//! caret lands where typing continues — on the callout's title, in the table's
//! first cell (Q7, ratified 2026-12-07).
//!
//! The two-edit trick places that caret: `apply_edits` applies last-first, so
//! handing it (head, tail) at one offset inserts tail then head and leaves the
//! caret at the end of the head — no caret surgery, one undo group.

use gpui::{Context, Window};

use crate::acts::{CalloutInsert, TableInsert};

use super::Workspace;

/// The callout type a bare `:callout` opens (Q7): Obsidian's default.
const DEFAULT_CALLOUT: &str = "note";

/// The column count a bare `:table` opens (Q7).
const DEFAULT_TABLE_COLS: usize = 3;

/// The most columns `:table` will draw. Past this the skeleton is a wall the
/// reader did not ask for; a wider table is typed, not inserted.
const MAX_TABLE_COLS: usize = 12;

impl Workspace {
    /// The palette row and the bare `:callout`: the default type.
    pub(crate) fn callout_insert(
        &mut self,
        _: &CalloutInsert,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.callout_command(String::new(), cx);
    }

    /// The palette row and the bare `:table`: the default width.
    pub(crate) fn table_insert(
        &mut self,
        _: &TableInsert,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.table_command(String::new(), cx);
    }

    /// `:callout [type]` — insert a callout box at the caret, caret on the
    /// title. The type is the word after `[!`; anything that could break out
    /// of the header (`]`, a newline, a `>`) is refused.
    pub(crate) fn callout_command(&mut self, kind: String, cx: &mut Context<Self>) {
        let kind = kind.trim().to_string();
        let kind = if kind.is_empty() {
            DEFAULT_CALLOUT.to_string()
        } else if !kind
            .chars()
            .all(|c| c.is_alphanumeric() || c == '-' || c == '_')
        {
            self.say(
                format!("a callout type is one word — letters, digits, - and _; got {kind}"),
                cx,
            );
            return;
        } else {
            kind
        };
        let head = format!("> [!{kind}] ");
        let tail = "\n> ".to_string();
        self.insert_at_caret(&head, &tail, cx);
    }

    /// `:table [cols]` — a header row, a separator, and two empty rows, the
    /// caret in the first cell (Q7). The width defaults to three.
    pub(crate) fn table_command(&mut self, cols: String, cx: &mut Context<Self>) {
        let cols = cols.trim();
        let cols = if cols.is_empty() {
            DEFAULT_TABLE_COLS
        } else {
            match cols.parse::<usize>() {
                Ok(n @ 1..=MAX_TABLE_COLS) => n,
                _ => {
                    self.say(
                        format!("a table width is a number from 1 to {MAX_TABLE_COLS}; got {cols}"),
                        cx,
                    );
                    return;
                }
            }
        };
        // The head ends inside the first cell, so the caret lands there; the
        // tail carries the rest of the header, the separator and two rows.
        let head = "| ".to_string();
        let mut tail = String::from(" |");
        for _ in 1..cols {
            tail.push_str("  |");
        }
        tail.push('\n');
        for _ in 0..cols {
            tail.push_str("| --- ");
        }
        tail.push_str("|\n");
        for _ in 0..2 {
            for _ in 0..cols {
                tail.push_str("|  ");
            }
            tail.push_str("|\n");
        }
        self.insert_at_caret(&head, &tail, cx);
    }

    /// The shared landing: the block goes in at the caret as one undo group,
    /// padded with newlines when the caret sits mid-line so the block starts
    /// and ends on its own lines. The caret ends at the head's end — the
    /// `apply_edits` last-first order makes the head the last edit applied.
    fn insert_at_caret(&mut self, head: &str, tail: &str, cx: &mut Context<Self>) {
        let Some(editor) = self.pane().active_tab().editor().cloned() else {
            self.say("no note under the keyboard to insert into", cx);
            return;
        };
        editor.update(cx, |editor, cx| {
            let text = editor.text();
            let at = editor.cursor_offset();
            let at_line_start = at == 0 || text.as_bytes()[at - 1] == b'\n';
            let at_line_end = at == text.len() || text.as_bytes()[at] == b'\n';
            let head = if at_line_start {
                head.to_string()
            } else {
                format!("\n{head}")
            };
            let tail = if at_line_end || tail.ends_with('\n') {
                tail.to_string()
            } else {
                format!("{tail}\n")
            };
            // (head, tail) at one offset: `apply_edits` walks last-first, so
            // the tail goes in first and the head lands before it, leaving the
            // caret at the head's end.
            editor.apply_edits(&[(at, at, head), (at, at, tail)], cx);
        });
    }

    /// The frontmatter half of `:props` (Q6): a note with no frontmatter gets
    /// an empty block at its head — the empty block is exactly when the
    /// properties view has nothing to show — and the caret stays where the
    /// reader was. A note that already has a block is left alone.
    pub(crate) fn ensure_frontmatter(&mut self, cx: &mut Context<Self>) {
        let Some(editor) = self.pane().active_tab().editor().cloned() else {
            return;
        };
        editor.update(cx, |editor, cx| {
            let text = editor.text();
            if shale_core::frontmatter::block(&text).is_some() {
                return;
            }
            let at = editor.cursor_offset();
            const BLOCK: &str = "---\n---\n";
            editor.apply_edits(&[(0, 0, BLOCK.to_string())], cx);
            // The reader's caret moved with the text, not to the block's end.
            editor.set_caret(at + BLOCK.len(), cx);
        });
    }
}
