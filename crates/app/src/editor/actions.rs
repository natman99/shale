//! The editor's editing handlers: the vim normal-mode entry point and the
//! handlers its key context wires to actions. `render` binds these; the keys
//! themselves are mapped in `crate::acts`.

use gpui::{Action, ClipboardEntry, ClipboardItem, Context, Window};
use shale_core::continuation::{EnterAction, enter_action};
use shale_core::mdstyle::Style;
use shale_core::vim::{Key, Mode, Outcome};

use crate::acts::*;

use super::{EditorEvent, MarkdownEditor, View};

/// What `:roll` did, in the shape the `rolls` table wants: the grammar as written
/// (no `!r` marker, no annotation), the total, and the dice bracket contents.
pub(crate) struct RollReport {
    /// The expression the line asked for, exactly as written.
    pub(crate) expr: String,
    /// The total that was rolled.
    pub(crate) total: i32,
    /// The dice between the brackets, exactly as written.
    pub(crate) dice: String,
}

impl MarkdownEditor {
    /// Status-bar hint for a half-typed command, e.g. `3d`, `2` or `df`.
    pub fn pending_hint(&self) -> String {
        let count = self.vim.count().map(|c| c.to_string()).unwrap_or_default();
        let op = self
            .vim
            .pending_operator()
            .map(|c| c.to_string())
            .unwrap_or_default();
        let motion = self
            .vim
            .pending_motion()
            .map(|c| c.to_string())
            .unwrap_or_default();
        if count.is_empty() && op.is_empty() && motion.is_empty() {
            String::new()
        } else {
            format!(" {count}{op}{motion}")
        }
    }
    pub(super) fn normal(&mut self, key: Key, window: &mut Window, cx: &mut Context<Self>) {
        // Preview is a reading view: the cursor is hidden and the buffer is
        // read-only, so motions that would move the caret are pointless — and
        // worse than pointless, because the caret would wander through the
        // markdown syntax the view hides. Here they scroll instead: `j`/`k`
        // step the view, `gg`/`G` jump its ends. Motions that cannot scroll
        // (`w`, `f`, operators, mode switches) are swallowed. The keys that
        // still reach the vim engine are the ones that do not move the caret
        // at all: the leader chords, search and its repeats, and `enter`
        // following a link.
        if self.view == View::Preview && !self.vim.awaiting_chord() {
            match key {
                Key::Char('j') => {
                    self.preview_scroll(self.line_height_px(), cx);
                    return;
                }
                Key::Char('k') => {
                    self.preview_scroll(-self.line_height_px(), cx);
                    return;
                }
                // The keys a reader keeps. `g` stays with the engine: it moves
                // the (hidden) caret to the top and the reveal scrolls the view
                // there, while `g t`/`g T` keep changing tabs and `g f` keeps
                // following links. Space is the leader, `/` searches, `n` and
                // `N` repeat it, and escape is escape.
                Key::Char('G') => {
                    // The end of what this view shows, not the end of the file's
                    // rows. A query note hangs its answer below the program, and a
                    // reader asking for the end of one wants the last row of the
                    // answer — which no caret position can reach, because the rows
                    // of an answer belong to no line of the file. The caret still
                    // goes to the end of the text, so what `n` and `g f` work on
                    // afterwards is the end the reader is looking at.
                    self.buffer.borrow_mut().buffer_end();
                    self.buffer
                        .borrow_mut()
                        .clamp_cursor_out_of_folds(&mut self.slot);
                    self.scroll_handle.scroll_to_bottom();
                    cx.notify();
                    return;
                }
                Key::Char(' ')
                | Key::Char('/')
                | Key::Char('g')
                | Key::Char('n')
                | Key::Char('N')
                | Key::Escape => {}
                // Everything else — caret motions, operators, counts, mode
                // switches — is disabled: preview scrolls, it does not move.
                _ => return,
            }
        }
        // The clipboard mirror, part 1: a `p` typed after a copy made in another
        // program pastes *that* rather than Shale's last yank. The read happens
        // only on the keys that are about to paste — reading the clipboard is a
        // round trip to whatever program owns it, and does not belong on every
        // keystroke.
        self.pull_from_clipboard(key, cx);
        // Which lines a queued proposal speaks for right now (roadmap P2.5b), handed to
        // the engine one keystroke before it decides whether a bare `y` is vim's yank or
        // an accept. Recomputed here rather than when the queue changed is what keeps it
        // honest mid-edit: a hunk stops being under review the moment it stops fitting,
        // and the key goes back to vim with no gap in between.
        self.vim.set_review_lines(self.review_lines());
        let before = self.buffer.borrow().text().to_string();
        let outcome =
            self.vim
                .handle_normal_key(key, &mut self.buffer.borrow_mut(), &mut self.slot);
        // Inside an embed, the section's edges are the caret's edges (roadmap P4.0b).
        self.clamp_to_embed();
        // A motion can ask for a row this view refuses to paint: `G` on a folded
        // program, `5G` inside a closed section. The fold commands already clamp when
        // they hide the caret's row; this is the same rule at the other door. Without
        // it the caret sits in a row nothing draws — the status bar says one thing and
        // the screen another, and the next `j` leaves from where the reader cannot see.
        self.buffer
            .borrow_mut()
            .clamp_cursor_out_of_folds(&mut self.slot);
        let changed = self.buffer.borrow().text() != before;
        if changed {
            self.mark_dirty(cx);
        }
        match outcome {
            Outcome::EnterInsert => {
                // A read-only buffer (preview) does not go into insert mode at
                // all. The buffer would refuse every keystroke anyway; refusing
                // the mode is what stops the user typing into a note that silently
                // swallows it, and it keeps every insert-only action — `enter`
                // continuing a list, `backspace`, the IME path — out of reach.
                if self.slot.is_read_only() {
                    tracing::debug!("insert refused: the note is read only");
                } else {
                    self.vim.enter_insert();
                    // Everything typed from here belongs to one undo step. When an
                    // operator (`cw`, `c$`) already changed the text it also already
                    // snapshotted, so join that step instead of starting a new one.
                    if changed {
                        self.buffer.borrow_mut().continue_undo_group();
                    } else {
                        self.buffer.borrow_mut().begin_undo_group();
                    }
                }
            }
            Outcome::FollowLink => {
                let cursor = self.buffer.borrow().cursor();
                self.refresh_caret_links();
                self.follow_link_at(cursor, cx);
            }
            Outcome::CreateLink => {
                let cursor = self.buffer.borrow().cursor();
                self.refresh_caret_links();
                self.create_link_at(cursor, cx);
            }
            // The engine decided a chord that asks for something the window owns
            // (a picker, not an edit). Dispatching the action rather than calling
            // into the workspace is what keeps the editor free of it: the action
            // travels up from here to the window that handles it, exactly as the
            // key would have.
            Outcome::QuickOpen => window.dispatch_action(QuickOpen.boxed_clone(), cx),
            // `space z`: the fold under the caret. The editor owns fold state, so
            // unlike the picker chords this one is answered here. It is the only
            // keyboard route to a fold in preview, where every caret motion (and so
            // `za`) is swallowed — and the route a query note needs, because its
            // fold starts shut.
            Outcome::ToggleFold => {
                self.buffer.borrow_mut().fold_toggle(&mut self.slot);
            }
            // `space s` is the other leader chord: the window owns the search.
            Outcome::SearchVault => window.dispatch_action(SearchVault.boxed_clone(), cx),
            // vim's `K`: the window owns the checker, so the lookup is asked for by
            // name and travels up to it. Inside a table `K` is still the row
            // motion, which the engine decides before it ever gets here.
            Outcome::Hover => window.dispatch_action(ShowNote.boxed_clone(), cx),
            // The leader's three view chords. They dispatch the same actions the
            // palette and the command line dispatch, so `space p` closes a checker's
            // panel and moves the badge exactly as `:preview` does rather than
            // becoming a second way to set a flag.
            Outcome::ViewRaw => window.dispatch_action(ViewRaw.boxed_clone(), cx),
            Outcome::ViewLive => window.dispatch_action(ViewLive.boxed_clone(), cx),
            Outcome::ViewPreview => window.dispatch_action(ViewPreview.boxed_clone(), cx),
            // `space y`: the outward copy, the same command `ctrl-shift-c` is bound
            // to. The window owns it, and answers with what the note has to give
            // (see `clipboard_candidate`).
            Outcome::YankClipboard => window.dispatch_action(CopyText.boxed_clone(), cx),
            // `]a` / `[a`: the agent-review marker's next and previous hunk. The
            // engine has no idea a queue of proposals exists, so this is a request
            // like the view chords, and it reaches the same commands the strip's bare
            // `j`/`k` and the palette reach.
            Outcome::ReviewNext => window.dispatch_action(ReviewNext.boxed_clone(), cx),
            Outcome::ReviewPrev => window.dispatch_action(ReviewPrev.boxed_clone(), cx),
            // `]t` / `[t`: the initiative tracker's turn (P7.1). The engine only knows a
            // bracket chord finished; which table is a fight and which row is marked is
            // the editor's answer, and these reach the same commands the palette does.
            Outcome::TurnNext => window.dispatch_action(TurnNext.boxed_clone(), cx),
            Outcome::TurnPrev => window.dispatch_action(TurnPrev.boxed_clone(), cx),
            // `y` / `x` / `za` on a line the review overlay is showing (P2.5b): the same
            // three commands the strip's keys and the palette reach. The engine only knew
            // the cursor was on a line under review; which proposal that is, and what
            // accepting it does, is the window's answer.
            Outcome::ReviewAccept => window.dispatch_action(ReviewAccept.boxed_clone(), cx),
            Outcome::ReviewReject => window.dispatch_action(ReviewReject.boxed_clone(), cx),
            Outcome::ReviewCollapse => window.dispatch_action(ReviewCollapse.boxed_clone(), cx),
            // `g t` / `g T`: the window owns the tabs, exactly as it owns the view
            // chords, and these reach the same commands `:tabnext` and the palette do.
            Outcome::TabNext => window.dispatch_action(TabNext.boxed_clone(), cx),
            Outcome::TabPrev => window.dispatch_action(TabPrev.boxed_clone(), cx),
            // `space d`: the window owns the frame, so the chord dispatches the
            // same action the palette does rather than setting a flag of its own.
            Outcome::ToggleFocus => window.dispatch_action(ToggleFocus.boxed_clone(), cx),
            // `space g`: the window owns the graph — the index, the simulation and the
            // tab it lives in — so the chord asks by name like every other leader
            // chord, and reaches the same command `:graph` and the palette do.
            Outcome::OpenGraph => window.dispatch_action(OpenGraph.boxed_clone(), cx),
            // `space e`: the window owns the frame, so the tree goes away by asking the
            // same command the palette and `:tree` run.
            Outcome::ToggleTree => window.dispatch_action(TreeToggle.boxed_clone(), cx),
            // `space b`: the strip is the frame's, so the chord asks the same command
            // `:sidebar` and the palette will run.
            Outcome::ToggleSidebar => {
                window.dispatch_action(crate::acts::SidebarToggle.boxed_clone(), cx)
            }
            Outcome::Stay | Outcome::Unhandled => {}
        }
        // The mirror, part 2: whatever the engine put in its register is now on the
        // system clipboard, so `y` in Shale is a copy other programs can see.
        self.mirror_register(cx);
        self.ensure_cursor_visible();
        cx.notify();
    }

    /// If `key` is a paste and the system clipboard holds something Shale did not
    /// put there, that text becomes the register before the engine sees the key.
    ///
    /// Only a key that will really paste asks: `p` after an operator (`dip`) is the
    /// paragraph motion, and a half-typed command is still waiting for its argument.
    /// Counts are fine — `3p` pastes the same text three times.
    fn pull_from_clipboard(&mut self, key: Key, cx: &mut Context<Self>) {
        if !matches!(key, Key::Char('p') | Key::Char('P')) || self.vim.awaiting_chord() {
            return;
        }
        let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) else {
            return;
        };
        if self.clipboard_mirror.as_ref() == Some(&text) {
            return;
        }
        self.vim.set_register(&text);
        self.clipboard_mirror = Some(text);
    }

    /// Pushes the engine's register to the system clipboard when it is not already
    /// there. Yank and delete are what fill the register, so both are cuts: that is
    /// the trade the user asked for, and the reason `space y` still exists — it is
    /// the one copy that says out loud what went, and the only one that can take a
    /// selection.
    fn mirror_register(&mut self, cx: &mut Context<Self>) {
        let Some(text) = self.vim.register_text() else {
            return;
        };
        if self.clipboard_mirror.as_deref() == Some(text) {
            return;
        }
        self.clipboard_mirror = Some(text.to_string());
        cx.write_to_clipboard(gpui::ClipboardItem::new_string(text.to_string()));
    }

    pub(super) fn insert_edit(&mut self, inserted: &str, cx: &mut Context<Self>) {
        // So `.` can replay an insert session, the engine collects the text.
        self.vim.note_inserted(inserted);
        self.mark_dirty(cx);
        self.ensure_cursor_visible();
        cx.notify();
    }

    // ----- action handlers ----------------------------------------------

    pub(super) fn on_escape(
        &mut self,
        _: &VimEscape,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.vim.enter_normal();
        self.buffer.borrow_mut().clear_selection();
        self.buffer.borrow_mut().end_undo_group();
        // The card is the pointer's, so it has no keyboard to hear `escape` with — and a
        // reader who starts typing without moving the mouse is stuck looking at a picture
        // of another note over the one they are working on. The window owns the card, so
        // the window decides what escape dismisses.
        cx.emit(crate::editor::EditorEvent::DismissPreview);
        cx.notify();
    }

    /// `:` — vim's command line. The window reads the word the user types next
    /// (see [`crate::ex`]); it is *not* the command palette, which is the fuzzy
    /// list on `ctrl-shift-p` and would turn `:w` into a guess.
    pub(super) fn on_colon(&mut self, _: &VimColon, window: &mut Window, cx: &mut Context<Self>) {
        window.dispatch_action(RunCommandLine.boxed_clone(), cx);
    }

    /// Enter in insert mode. Ordinary rows get a newline; a row that opens a
    /// list, task or quote carries its marker onto the new row (Obsidian), and a
    /// row that holds *nothing but* its marker loses it, which is how a list ends
    /// without typing a second empty item. The marker text is inserted as ordinary
    /// insert text, so it joins the session's undo group and `.` replays it.
    pub(super) fn on_newline(&mut self, _: &Newline, _window: &mut Window, cx: &mut Context<Self>) {
        if self.vim.mode() != Mode::Insert {
            return;
        }
        let cursor = self.buffer.borrow().cursor();
        let in_code = self.row_is_code(cursor);
        // The text is borrowed to *decide*, and every arm below changes it. Taking
        // the decision into a value first is what ends the borrow before the edit.
        let action = enter_action(self.buffer.borrow().text(), cursor, in_code);
        match action {
            EnterAction::Continue { text } => {
                self.buffer.borrow_mut().insert(&self.slot, &text);
                self.insert_edit(&text, cx);
            }
            EnterAction::Clear { start, end } => {
                // The marker (indent included) goes away and the row is left
                // blank, with the cursor back at its start.
                self.buffer
                    .borrow_mut()
                    .delete_range(&self.slot, start, end);
                self.insert_edit("", cx);
            }
            EnterAction::Newline => {
                self.buffer.borrow_mut().insert(&self.slot, "\n");
                self.insert_edit("\n", cx);
            }
        }
    }

    /// Whether the row holding `offset` is inside a fenced code block, where
    /// `-`, `>` and `1.` are literal text and must not be continued.
    fn row_is_code(&mut self, offset: usize) -> bool {
        self.refresh_styles();
        let (row, _) = self.buffer.borrow().row_col(offset);
        let start = self.buffer.borrow().line_start(row);
        let end = self.buffer.borrow().line_end(row);
        self.spans_in(start, end)
            .into_iter()
            .any(|(_, _, style)| matches!(style, Style::CodeBlock | Style::CodeFence))
    }

    pub(super) fn on_next_line(
        &mut self,
        _: &NextLine,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.vim.mode() == Mode::Insert {
            return;
        }
        self.buffer
            .borrow_mut()
            .next_line_first_non_blank(&self.slot);
        self.ensure_cursor_visible();
        cx.notify();
    }

    pub(super) fn on_backspace(
        &mut self,
        _: &Backspace,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.buffer.borrow_mut().backspace(&self.slot);
        self.insert_edit("", cx);
    }

    pub(super) fn on_delete_forward(
        &mut self,
        _: &DeleteForward,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.buffer.borrow_mut().delete_forward(&self.slot);
        self.insert_edit("", cx);
    }

    /// `ctrl-backspace` in insert mode: delete the word before the cursor, which
    /// is vim's `i_CTRL-W` and the same pair normal-mode `db` makes. It joins the
    /// insert session's undo group, exactly as the backspace key does.
    pub(super) fn on_delete_word_back(
        &mut self,
        _: &DeleteWordBack,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.buffer.borrow_mut().delete_word_back(&self.slot);
        self.insert_edit("", cx);
    }

    /// `tab` in insert mode: a tab character at the cursor. Shale indents notes
    /// with tabs, so the key writes the file's own indentation rather than spaces.
    /// It is ordinary insert text, so one `u` takes one tab away and `.` replays it.
    pub(super) fn on_insert_tab(
        &mut self,
        _: &InsertTab,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.vim.mode() != Mode::Insert {
            return;
        }
        self.buffer.borrow_mut().insert(&self.slot, "\t");
        self.insert_edit("\t", cx);
    }

    /// `shift-tab` in insert mode: one indent level off the line the cursor is on
    /// ([`shale_core::buffer::indent_cut`]). It answers wherever on the line the
    /// cursor sits, and does nothing to a line that has no indent to take.
    pub(super) fn on_outdent_line(
        &mut self,
        _: &OutdentLine,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.vim.mode() != Mode::Insert {
            return;
        }
        // Decide first, edit second: finding the cut borrows the text, and the
        // delete takes the buffer mutably.
        let (start, cut) = {
            let b = self.buffer.borrow();
            let row = b.row_col(b.cursor()).0;
            let start = b.line_start(row);
            let cut = shale_core::buffer::indent_cut(&b.text()[start..b.line_end(row)]);
            (start, cut)
        };
        if cut == 0 {
            return;
        }
        self.buffer
            .borrow_mut()
            .delete_range(&self.slot, start, start + cut);
        self.insert_edit("", cx);
    }

    pub(super) fn on_move_left(
        &mut self,
        _: &MoveLeft,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.buffer.borrow_mut().move_left();
        self.ensure_cursor_visible();
        cx.notify();
    }

    pub(super) fn on_move_right(
        &mut self,
        _: &MoveRight,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.buffer.borrow_mut().move_right();
        self.ensure_cursor_visible();
        cx.notify();
    }

    pub(super) fn on_move_up(&mut self, _: &MoveUp, _window: &mut Window, cx: &mut Context<Self>) {
        if self.view == View::Preview {
            self.preview_scroll(-self.line_height_px(), cx);
            return;
        }
        self.buffer.borrow_mut().move_up(&self.slot);
        self.ensure_cursor_visible();
        cx.notify();
    }

    pub(super) fn on_move_down(
        &mut self,
        _: &MoveDown,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.view == View::Preview {
            self.preview_scroll(self.line_height_px(), cx);
            return;
        }
        self.buffer.borrow_mut().move_down(&self.slot);
        self.ensure_cursor_visible();
        cx.notify();
    }

    /// How many display rows this view shows right now: what a page is measured in.
    /// The scroll handle knows the viewport and the font knows the row; nothing else
    /// in the editor gets to claim a page size.
    pub(super) fn visible_rows(&self) -> usize {
        let height = f32::from(self.scroll_handle.bounds().size.height);
        let row = f32::from(self.line_height_px());
        if row <= 0. {
            return 1;
        }
        (height / row).floor().max(1.) as usize
    }

    /// A page is the engine's own count machinery: `j` with the number of rows the
    /// view shows typed in front of it. Paging therefore *is* the motion the letters
    /// make — display rows, visual selection extended, the view scrolling at the
    /// edge — and a half page is the same motion with half the count. Preview has no
    /// caret to move, so there it scrolls the same distance.
    pub(super) fn page(
        &mut self,
        rows: usize,
        down: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if rows == 0 {
            return;
        }
        if self.view == View::Preview {
            let step = self.line_height_px() * rows as f32;
            self.preview_scroll(if down { step } else { -step }, cx);
            return;
        }
        for digit in rows.to_string().chars() {
            self.normal(Key::Char(digit), window, cx);
        }
        self.normal(Key::Char(if down { 'j' } else { 'k' }), window, cx);
    }

    /// The height of one display line in pixels — the step `j`/`k` scroll the
    /// preview by.
    fn line_height_px(&self) -> gpui::Pixels {
        gpui::px(crate::theme::line_height(self.font_size))
    }

    /// Scroll the preview view by `dy` pixels (positive = down), clamped to the
    /// scrollable range. The caret does not move: preview has none to move.
    fn preview_scroll(&mut self, dy: gpui::Pixels, cx: &mut Context<Self>) {
        let off = self.scroll_handle.offset();
        // `offset()` runs from 0 down to `-max_offset()`: the handle reports
        // the scrollable distance as a positive magnitude.
        let max = self.scroll_handle.max_offset();
        let y = (off.y - dy).min(gpui::px(0.)).max(-max.y);
        self.scroll_handle.set_offset(gpui::point(off.x, y));
        cx.notify();
    }

    pub(super) fn on_undo(&mut self, _: &Undo, _window: &mut Window, cx: &mut Context<Self>) {
        tracing::debug!(
            undo_depth = self.buffer.borrow().undo_depth(),
            "undo action"
        );
        // Undo and redo are edits, so a read-only buffer refuses them; marking the
        // note dirty for a step that changed nothing would have the autosave write
        // a note nobody changed.
        let before = self.buffer.borrow().change_id();
        self.buffer.borrow_mut().undo(&self.slot);
        if self.buffer.borrow().change_id() != before {
            self.mark_dirty(cx);
        }
        self.ensure_cursor_visible();
        cx.notify();
    }

    pub(super) fn on_redo(&mut self, _: &Redo, _window: &mut Window, cx: &mut Context<Self>) {
        tracing::debug!(
            redo_depth = self.buffer.borrow().redo_depth(),
            "redo action"
        );
        let before = self.buffer.borrow().change_id();
        self.buffer.borrow_mut().redo(&self.slot);
        if self.buffer.borrow().change_id() != before {
            self.mark_dirty(cx);
        }
        self.ensure_cursor_visible();
        cx.notify();
    }

    /// The selection as byte offsets `(low, high)`, however it was made: vim's visual
    /// selection, or a mouse drag. `None` when nothing is selected — and an empty
    /// drag counts as nothing selected, because copying it would copy nothing.
    pub(crate) fn selection(&self) -> Option<(usize, usize)> {
        let range = match self.vim.mode() {
            Mode::Visual | Mode::VisualLine => self.vim.selection_range(&self.buffer.borrow()),
            _ => self
                .buffer
                .borrow()
                .selection()
                .map(|(a, h)| (a.min(h), a.max(h))),
        };
        range.filter(|(a, h)| a != h)
    }

    /// The text the one outward copy hands to the system clipboard — `ctrl-shift-c`,
    /// `space y`, `:y`/`:yank`/`:clip`/`:copy` all ask for this: the selection when
    /// there is one, because that is what the user was looking at, and otherwise the
    /// last yank or delete, which is what they meant when they were holding a copy in
    /// the vim register. `None` when Shale holds nothing to give away.
    pub(crate) fn clipboard_candidate(&self) -> Option<String> {
        if let Some((a, h)) = self.selection() {
            return Some(self.buffer.borrow().text()[a..h].to_string());
        }
        self.vim
            .register_text()
            .filter(|text| !text.is_empty())
            .map(str::to_string)
    }

    pub(super) fn on_paste(&mut self, _: &PasteText, _window: &mut Window, cx: &mut Context<Self>) {
        // One decision, made once: what the clipboard is holding decides what a
        // paste is. A picture the app can show becomes a file in the vault and an
        // embed at the caret; everything else is the text this key has always
        // pasted. The two branches never meet, so a paste can only do one of them.
        let item = cx.read_from_clipboard();
        match item.as_ref().map(classify_clipboard) {
            Some(Pasteboard::Image(image)) => self.paste_image(image, cx),
            Some(Pasteboard::Unshowable(image)) => self.refuse_paste(
                &format!(
                    "{} is not a picture Shale can show",
                    image.format.mime_type()
                ),
                cx,
            ),
            Some(Pasteboard::Text) | Some(Pasteboard::Nothing) | None => self.paste_text(cx),
        }
    }

    /// The picture half of a paste: write the bytes into the vault's attachment
    /// folder, then put the embed where the caret stands.
    ///
    /// The file is only written once the note can take the embed: a read-only note
    /// would otherwise end up with a picture in its vault and no way to see which
    /// note asked for it.
    fn paste_image(&mut self, image: &gpui::Image, cx: &mut Context<Self>) {
        if self.is_read_only() {
            self.refuse_paste(
                "this note is read-only, so the picture has nowhere to go",
                cx,
            );
            return;
        }
        let Some(vault) = self.vault.clone() else {
            self.refuse_paste(
                "this note is not in a vault, so there is nowhere to keep it",
                cx,
            );
            return;
        };
        let when = std::time::SystemTime::now();
        match vault.capture(
            &image.bytes,
            None,
            &self.attachment_folder,
            image.format.extension(),
            when,
        ) {
            Ok(rel) => self.attach_embed(rel, cx),
            Err(err) => self.refuse_paste(&format!("{err:#}"), cx),
        }
    }

    /// The note asks for a file the vault already owns: the embed goes in below the
    /// caret and the window is told, so the file list and the status line follow.
    ///
    /// A line of its own, because the renderer draws a picture for a line that *is*
    /// an embed — inline would leave the reader looking at brackets where a picture
    /// should be. Below the caret rather than through it, because a drop should not
    /// cut a reader's sentence in half; an empty line under the caret is taken
    /// outright instead of being doubled.
    pub(crate) fn attach_embed(&mut self, rel: std::path::PathBuf, cx: &mut Context<Self>) {
        let embed = shale_core::attachments::embed_text(&rel);
        let (offset, text) = {
            let buffer = self.buffer.borrow();
            let (row, _) = buffer.row_col(buffer.cursor());
            let (start, end) = (buffer.line_start(row), buffer.line_end(row));
            if start == end {
                (start, embed.clone())
            } else {
                (end, format!("\n{embed}"))
            }
        };
        let before = self.buffer.borrow().change_id();
        self.buffer
            .borrow_mut()
            .insert_at(&self.slot, offset, &text);
        // Same rule as a text paste: a refused insert is not an edit, and
        // replaying it with `.` would be a second paste that did nothing.
        if self.buffer.borrow().change_id() != before {
            self.insert_edit(&text, cx);
        }
        cx.emit(EditorEvent::AttachmentCaptured { path: rel });
    }

    /// Roll the `!r` line under the cursor — or the `!r` cell of the table row
    /// under it (P7.8, ruled 2026-12-07: the combat log's Amount cell is the same
    /// fact as a roll on its own line, and `:roll` owes it the same write-back) —
    /// and write the result back (roadmap P7.2; user ruling: dice results may
    /// mutate the source file). The edit
    /// is an ordinary buffer edit — dirty, autosaved, and undone by `u` like any other.
    /// Nothing here re-rolls a line that already carries a result silently: the roll
    /// happens when the reader asks, once, and the annotation is what every later
    /// render reads.
    pub(crate) fn roll_at_caret(&mut self, cx: &mut Context<Self>) -> Result<RollReport, String> {
        // Preview has no caret — the view scrolls instead of moving — and the caret is
        // `:roll`'s whole argument. Refuse with the way out rather than the buffer's
        // read-only mechanics, which name the wrong thing: the note is not locked,
        // this view is just not the one that points.
        if self.view == View::Preview {
            return Err("preview has no caret \u{2014} :live to roll".to_string());
        }
        let (start, end, line) = {
            let buffer = self.buffer.borrow();
            let (row, _) = buffer.row_col(buffer.cursor());
            let start = buffer.line_start(row);
            let end = buffer.line_end(row);
            (start, end, buffer.text()[start..end].to_string())
        };
        // The unit to roll: the whole line when it is a roll request, or the cell
        // under the caret when the line is a table row. Only rows that start with
        // `|` are split — prose with a pipe in it stays prose — the same statement
        // the indexer's `roll_rows` makes, so the two doors agree on what a cell is.
        let cursor = self.buffer.borrow().cursor();
        let whole_line = shale_core::dice::roll_request(&line).is_some();
        let (unit_start, unit_end, unit_text, body) = if whole_line {
            (
                start,
                end,
                line.clone(),
                shale_core::dice::roll_request(&line)
                    .unwrap_or_default()
                    .to_string(),
            )
        } else if line.trim_start().starts_with('|') {
            match table_roll_cell(&line, cursor - start) {
                Some((cell_start, cell_end, body)) => (
                    start + cell_start,
                    start + cell_end,
                    line[cell_start..cell_end].to_string(),
                    body,
                ),
                None => {
                    return Err(
                        "the cursor is not on a `!r` line or in a `!r` table cell".to_string()
                    );
                }
            }
        } else {
            return Err("the cursor is not on a `!r` line".to_string());
        };
        let (head, _) = shale_core::dice::split_annotation(&body);
        let r = match shale_core::dice::parse_roll(head) {
            Ok(r) => r,
            Err(error) => return Err(error.said()),
        };
        let mut rng = shale_core::dice::Rng::from_clock();
        let outcome = shale_core::dice::roll(&r, &mut rng);
        let new_unit = if whole_line {
            shale_core::dice::set_annotation(&unit_text, &r, &outcome)
        } else {
            // The cell keeps its padding: the pipes stay where the table put them.
            let lead = &unit_text[..unit_text.len() - unit_text.trim_start().len()];
            let trail = &unit_text[unit_text.trim_end().len()..];
            format!(
                "{lead}{}{trail}",
                shale_core::dice::set_annotation(unit_text.trim(), &r, &outcome)
            )
        };
        let before = self.buffer.borrow().change_id();
        {
            // One undo group: the roll is a delete and an insert, and `u` owes the
            // reader one step back to the line as written, not half a roll.
            let mut buffer = self.buffer.borrow_mut();
            buffer.begin_undo_group();
            buffer.delete_range(&self.slot, unit_start, unit_end);
            buffer.insert_at(&self.slot, unit_start, &new_unit);
            buffer.end_undo_group();
        }
        // Same rule as a refused paste: a read-only buffer did not change, and the
        // caller must not record a roll that never reached a file.
        if self.buffer.borrow().change_id() == before {
            return Err("this buffer is read-only".to_string());
        }
        // Dirty, like any edit the app made on the reader's behalf — but *not* the
        // vim `.` register: replaying a roll would insert the same numbers again,
        // and a roll is an event, not text to paste.
        self.mark_dirty(cx);
        cx.notify();
        let dice = shale_core::dice::read_annotation(
            shale_core::dice::annotation(&outcome, &r)
                .trim_start_matches(shale_core::dice::ARROW)
                .trim_start(),
        )
        .map(|a| a.dice)
        .unwrap_or_default();
        Ok(RollReport {
            expr: head.to_string(),
            total: outcome.total,
            dice,
        })
    }

    fn refuse_paste(&mut self, reason: &str, cx: &mut Context<Self>) {
        cx.emit(EditorEvent::AttachmentRefused {
            reason: reason.to_string(),
        });
    }

    fn paste_text(&mut self, cx: &mut Context<Self>) {
        if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
            // The clipboard becomes the vim register as well, so `p`, `P` and `.`
            // can carry the same text on: pasting from outside is how a register
            // gets filled from another program. Recording it as the mirror keeps the
            // next `p` from reading the clipboard again for the same text.
            self.vim.set_register(&text);
            self.clipboard_mirror = Some(text.clone());
            let before = self.buffer.borrow().change_id();
            self.buffer.borrow_mut().insert(&self.slot, &text);
            // A refused paste (a read-only buffer) is not an edit, and must not
            // join the `.` register either: replaying it would be a second paste
            // that also did nothing.
            if self.buffer.borrow().change_id() != before {
                self.insert_edit(&text, cx);
            }
        }
    }
}

/// What a paste would do with what the clipboard is holding.
///
/// The order matters: a picture wins over text, because the programs that put a
/// picture on the clipboard often leave a text form beside it, and the reader
/// pressing paste next to a caret in a note wants the picture they copied.
enum Pasteboard<'a> {
    Nothing,
    Text,
    Image(&'a gpui::Image),
    /// A picture, in a format this app cannot draw. Keeping it would fill the
    /// vault with files that never show up anywhere, so it is refused by name.
    Unshowable(&'a gpui::Image),
}

fn classify_clipboard(item: &ClipboardItem) -> Pasteboard<'_> {
    for entry in &item.entries {
        if let ClipboardEntry::Image(image) = entry {
            // The same predicate the tree uses to decide a file is a picture: one
            // rule for "can Shale show this", not one for the tree and another for
            // the clipboard.
            let probe = format!("x.{}", image.format.extension());
            return if shale_core::vault::is_image_name(&probe) {
                Pasteboard::Image(image)
            } else {
                Pasteboard::Unshowable(image)
            };
        }
    }
    if item.text().is_some() {
        Pasteboard::Text
    } else {
        Pasteboard::Nothing
    }
}

/// The `|`-delimited cell under `caret` (a byte offset inside a table row), when
/// that cell is a roll request: (cell start, cell end, the text after `!r`), the
/// bounds byte offsets inside `line` and exclusive of the pipes. A caret sitting
/// on a pipe belongs to the cell on its left. Pipes inside a cell's text are not
/// tracked — a combat-log cell is plain text, and a cell split by a stray pipe
/// simply fails the roll parse, which is the honest answer rather than a smarter
/// guess.
fn table_roll_cell(line: &str, caret: usize) -> Option<(usize, usize, String)> {
    let mut cell_start = 0;
    loop {
        let cell_end = line[cell_start..]
            .find('|')
            .map_or(line.len(), |i| cell_start + i);
        if caret <= cell_end {
            let body = shale_core::dice::roll_request(&line[cell_start..cell_end])?;
            return Some((cell_start, cell_end, body.to_string()));
        }
        if cell_end >= line.len() {
            return None;
        }
        cell_start = cell_end + 1;
    }
}
