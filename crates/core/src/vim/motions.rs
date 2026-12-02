//! The normal-mode state machine: what a bare key does to the cursor.
//!
//! Motions, the pending-command prefixes (`g`, `f`, `i`, `z`) and the insert
//! transitions. The state it reads and writes is [`Vim`]'s, and the vocabulary it
//! matches on lives with the struct in `vim/mod.rs`; the operators it hands off to
//! are in [`crate::vim::operators`], and the table commands in
//! [`crate::vim::tables`].

use crate::buffer::{Buffer, ViewSlot};
use crate::table;
use crate::table::Located;

use super::tables::snap_cell_motion;
use super::{FindRecord, Key, Mode, Operator, Outcome, Pending, Register, Vim, char_range, repeat};

impl Vim {
    /// The normal-mode state machine: motions, operators and insert transitions.
    pub(super) fn handle_motion_key(
        &mut self,
        key: Key,
        buf: &mut Buffer,
        view: &mut ViewSlot,
    ) -> Outcome {
        // The table under the cursor, if any. Parsed per key: the scan is cheap
        // (it bails out at once when the text has no pipe) and every table edit
        // below invalidates it anyway.
        let tables = table::tables(buf.text());
        let located = table::locate(&tables, buf.cursor());

        // A digit extends the count. A bare `0` (with no count in progress) is
        // the line-start motion instead. A digit that is the argument of a
        // half-typed command (`f0`) is a literal, not a count.
        if let Key::Char(c @ '0'..='9') = key
            && !self.waiting_for_literal()
        {
            if c == '0' && self.count.is_none() && self.pending == Pending::None {
                self.zero_motion(buf, view);
                return Outcome::Stay;
            }
            self.count = Some(self.count.unwrap_or(0) * 10 + (c as usize - '0' as usize));
            return Outcome::Stay;
        }

        // A find is waiting for its character.
        if let Pending::Find {
            op,
            count,
            forward,
            inclusive,
        } = self.pending
        {
            self.pending = Pending::None;
            let Key::Char(c) = key else {
                return Outcome::Unhandled;
            };
            let start = buf.cursor();
            self.last_find = Some(FindRecord {
                c,
                forward,
                inclusive,
            });
            buf.find_char(c, forward, inclusive, count);
            // Inside a cell, a find that would land outside it counts as "not
            // found": the cursor stays put and an operator is cancelled.
            if located.is_some_and(|loc| !loc.cell.contains(buf.cursor())) {
                buf.set_cursor(start);
                return Outcome::Stay;
            }
            let Some(op) = op else {
                return Outcome::Stay;
            };
            let end = buf.cursor();
            if start == end {
                // Nothing found: the operator is cancelled, as in vim.
                return Outcome::Stay;
            }
            let (lo, hi) = if end > start {
                // A forward `f` lands *on* the character, which the operator
                // must include.
                (
                    start,
                    if inclusive {
                        buf.next_char_boundary(end)
                    } else {
                        end
                    },
                )
            } else {
                (end, start)
            };
            return self.apply_range(op, lo, hi, buf, view);
        }

        // A text object is waiting for its scope: `diw`, `dap`, `2aw`, `diL`,
        // `ci*`, `` da` ``, `dat`.
        if let Pending::TextObject { op, count, around } = self.pending {
            self.pending = Pending::None;
            let Key::Char(scope) = key else {
                return Outcome::Unhandled;
            };
            let inner = !around;
            let cursor = buf.cursor();
            let Some((lo, mut hi)) = Self::object_range(buf, located, cursor, scope, inner) else {
                // Nothing of that kind under the cursor: the operator is
                // cancelled rather than let loose on a range nobody asked for,
                // exactly as a find that matches nothing is.
                return Outcome::Stay;
            };
            // A count typed before a word, WORD or paragraph object. vim counts
            // the text as alternating units — object, gap, object, gap — starting
            // from the object the cursor is on, and the sweep ends at the end of
            // the Nth unit for an inner object and the 2Nth for an around one.
            // That is why `d2iw` deletes the word *and its space* but not the next
            // word, while `d2aw` takes both words and the gap between them; the
            // probe table in `tests::pairs::a_count_reaches_to_the_nth_unit` is the
            // record of it. An object found for an even unit is held in `open` so
            // the next unit can finish taking it, which is also what stops the
            // search from finding the same object twice.
            //
            // The markdown objects and a table cell are single constructs, so a
            // count there is ignored rather than guessed at.
            if matches!(scope, 'w' | 'W' | 'p') {
                let units = if inner {
                    count
                } else {
                    count.saturating_mul(2)
                };
                // The object just taken covers unit 1 for `i` and units 1 and 2
                // for `a` (the word and its gap), so the units left to take start
                // after that.
                let mut step = if inner { 2 } else { 3 };
                let mut scan = hi;
                let mut open: Option<(usize, usize)> = None;
                while step <= units {
                    if step % 2 == 1 && open.is_none() {
                        // An object unit with nothing held over: the object after
                        // the gap, taken whole.
                        let mut at = scan;
                        while at < buf.text().len()
                            && buf.text()[at..]
                                .chars()
                                .next()
                                .is_some_and(|c| c.is_whitespace())
                        {
                            at = buf.next_char_boundary(at);
                        }
                        match Self::object_range(buf, located, at, scope, inner) {
                            Some(object) if object.1 > scan => {
                                hi = object.1;
                                // A word object at the end of a line reaches *back*
                                // to its leading space rather than forward, and that
                                // is vim's signal that the sequence of units ends
                                // with it: `d2aw` on `hello world\nsecond` stops
                                // before the line break.
                                if object.0 < scan {
                                    break;
                                }
                                scan = object.1;
                            }
                            _ => break,
                        }
                    } else if step % 2 == 0 {
                        // The gap up to the next object. The gap's own end is what
                        // the sweep reaches, not the object's: an `aw` at the end of
                        // a line reaches *back* to the word's leading space, and
                        // taking that as the unit boundary would put the space on the
                        // wrong side of the cut.
                        let mut at = scan;
                        while at < buf.text().len()
                            && buf.text()[at..]
                                .chars()
                                .next()
                                .is_some_and(|c| c.is_whitespace())
                        {
                            at = buf.next_char_boundary(at);
                        }
                        if at >= buf.text().len() {
                            break;
                        }
                        let object = match Self::object_range(buf, located, at, scope, inner) {
                            Some(object) => object,
                            None => break,
                        };
                        if object.1 <= scan {
                            break;
                        }
                        hi = hi.max(at);
                        open = Some(object);
                    } else {
                        // The object itself, the one the previous unit reached.
                        let object = match open.take() {
                            Some(object) => object,
                            None => break,
                        };
                        if object.1 <= scan {
                            break;
                        }
                        hi = object.1;
                        scan = object.1;
                    }
                    step += 1;
                }
            }
            let Some(op) = op else {
                // Bare `iw`/`ip`: a motion. In visual mode it *is* the
                // selection; in normal mode it just moves the cursor.
                if self.mode.is_visual() {
                    let head = if hi > lo {
                        buf.prev_char_boundary(hi)
                    } else {
                        lo
                    };
                    buf.set_selection(lo, head);
                } else {
                    buf.set_cursor(lo);
                }
                return Outcome::Stay;
            };
            return self.apply_range(op, lo, hi, buf, view);
        }

        // A replace is waiting for its character: `rx`, `3rx`.
        if let Pending::Replace { count } = self.pending {
            self.pending = Pending::None;
            let Key::Char(c) = key else {
                return Outcome::Unhandled;
            };
            let start = buf.cursor();
            let (_, mut hi) = char_range(buf, start, count);
            // A table's pipes are not characters the cursor may replace: that would
            // take the table apart one keystroke at a time.
            if let Some(loc) = located {
                hi = hi.min(loc.cell.end);
            }
            if located.is_some() && c == '|' {
                // A pipe written over a cell's content splits the row. The keystroke
                // is refused rather than leaving a table that no longer parses.
                return Outcome::Stay;
            }
            if c == '\n' {
                // vim answers `5r<CR>` with a *single* line break for the whole run.
                // Inside a table that would fold the row into the prose below it, so
                // the keystroke is refused there rather than half-working.
                if located.is_some() || view.is_read_only() {
                    return Outcome::Stay;
                }
                buf.delete_range(view, start, hi);
                buf.insert_at(view, start, "\n");
                buf.set_cursor(start);
                return Outcome::Stay;
            }
            let replaced = buf.text()[start..hi].chars().count();
            if replaced == 0 || view.is_read_only() {
                return Outcome::Stay;
            }
            let text = c.to_string().repeat(replaced);
            buf.delete_range(view, start, hi);
            buf.insert_at(view, start, &text);
            // The cursor ends on the last replaced character, as it does in vim.
            buf.set_cursor(buf.prev_char_boundary(start + text.len()));
            return Outcome::Stay;
        }

        // An operator in progress consumes the next key as its motion.
        if let Pending::Operator { op, count } = self.pending {
            self.pending = Pending::None;
            let motion_count = self.count.take().unwrap_or(1);
            // Vim multiplies a count given on both sides of the operator.
            return self.apply_operator(op, count * motion_count, key, buf, view);
        }

        // A `"` in progress takes the register name, and the count typed before
        // it (`"a3p`) belongs to what follows.
        if let Pending::Register { count } = self.pending {
            self.pending = Pending::None;
            self.count = None;
            return match key {
                Key::Char(c) if Vim::register_name(c) => {
                    self.pending_register = Some(c);
                    self.count = Some(count);
                    Outcome::Stay
                }
                _ => Outcome::Unhandled,
            };
        }

        if let Pending::Goto { count } = self.pending {
            self.pending = Pending::None;
            let count = self.count.take().unwrap_or(count);
            return match key {
                Key::Char('g') => {
                    if count > 1 {
                        buf.goto_line(count - 1);
                    } else {
                        buf.buffer_start();
                    }
                    Outcome::Stay
                }
                // `gv`: put back the selection that was last active, in the mode it
                // was in, with the cursor on the end it was on. vim remembers the
                // last visual area even across an operator that consumed it, which
                // is what makes `viwd` then `gvd` delete the same text twice.
                Key::Char('v') => {
                    let Some(record) = self.last_visual else {
                        return Outcome::Unhandled;
                    };
                    self.mode = if record.linewise {
                        Mode::VisualLine
                    } else {
                        Mode::Visual
                    };
                    buf.set_selection(record.anchor, record.head);
                    Outcome::Stay
                }
                // `gd` — go to definition, the LSP habit — and the older `gx` both
                // follow the link under the cursor.
                Key::Char('d') | Key::Char('x') => Outcome::FollowLink,
                // `gD`: the same, but a target that resolves to nothing is created
                // first, beside the note the user is standing in.
                Key::Char('D') => Outcome::CreateLink,
                // `g f` is Shale's quick-open. vim's `gf` edits the file named
                // under the cursor; here the name is typed, so the chord opens the
                // picker instead — and it is one of the ways in now that `ctrl-o`
                // belongs to the jump chain.
                Key::Char('f') => Outcome::QuickOpen,
                // `g t` / `g T`: the tabs. A count is not honoured (`3gt` is "the
                // next tab", not "tab three") — the outcome carries no number, and
                // the tab bar is short enough that walking it is the common case.
                Key::Char('t') => Outcome::TabNext,
                Key::Char('T') => Outcome::TabPrev,
                _ => Outcome::Unhandled,
            };
        }

        // A fold command: `z` plus the command letter. The second key arrives
        // through the action it is already bound to (`a`, `c`, `o`, `d`) or one
        // added for the shifted forms, so the engine only has to interpret it.
        if let Pending::Fold = self.pending {
            self.pending = Pending::None;
            let Key::Char(c) = key else {
                return Outcome::Unhandled;
            };
            // `za` on a line a proposal is sitting on is the proposal's, not vim's: it
            // collapses the proposal's additions to a count or brings them back
            // (roadmap P2.5b). The fold it would have done is the one thing the overlay
            // takes here, and only on those lines.
            if c == 'a' && self.on_review_line(buf) {
                return Outcome::ReviewCollapse;
            }
            match c {
                'a' => buf.fold_toggle(view),
                'c' => buf.fold_close(view),
                'o' => buf.fold_open(view),
                // `zd` removes the fold the cursor is on. A fold is a closed
                // region here, not a stored definition, so that is the same as
                // opening it.
                'd' => buf.fold_open(view),
                'M' => buf.fold_close_all(view),
                'R' | 'E' => buf.fold_open_all(view),
                _ => return Outcome::Unhandled,
            }
            return Outcome::Stay;
        }

        let count = self.count.take().unwrap_or(1);
        // `alt+hjkl` moves a whole row or column of the table the cursor is in.
        // Outside a table the keys do nothing, so they stay unhandled.
        if let Key::AltChar(c) = key {
            let Some(loc) = located else {
                return Outcome::Unhandled;
            };
            let Some(table) = tables.get(loc.table) else {
                return Outcome::Unhandled;
            };
            let count = count as isize;
            match c {
                'h' => table::move_column(buf, view, table, loc.row, loc.column, -count),
                'l' => table::move_column(buf, view, table, loc.row, loc.column, count),
                'k' => table::move_row(buf, view, table, loc.row, loc.column, -count),
                'j' => table::move_row(buf, view, table, loc.row, loc.column, count),
                _ => return Outcome::Unhandled,
            }
            return Outcome::Stay;
        }
        // Inside a cell the table commands come first: `H`/`L` jump columns,
        // `J`/`K` step through cells, and `o`/`I`/`A` act on the cell rather
        // than the whole row. Plain `j`/`k` fall through to the ordinary line
        // motions below, which is what lets the cursor reach a table's delimiter
        // row when live preview is drawing it.
        if let Some(loc) = located
            && let Some(outcome) = self.table_command(key, count, &tables, loc, buf, view)
        {
            return outcome;
        }
        // The motions that follow are the ordinary (non-table) ones; a table row
        // adjusts where they come to rest below.
        match key {
            // Motions
            // `h`/`l` stop at the line's edges in normal mode, which is vim's rule:
            // a `0` then `h` does not land on the line above, just as `$` then `l`
            // does not land on the line below. Characterwise visual is the exception
            // in both directions, because there the newline is part of the selection
            // and the head has to be able to sit on it. Linewise visual (`V`) keeps
            // the edges, where `h`/`l` walk along the row.
            Key::Char('h') => repeat(count, || match self.mode {
                Mode::Visual => buf.move_left(),
                _ => buf.move_left_stay_on_line(),
            }),
            Key::Char('j') => repeat(count, || buf.move_down(view)),
            Key::Char('k') => repeat(count, || buf.move_up(view)),
            Key::Char('l') => repeat(count, || match self.mode {
                Mode::Visual => buf.move_right(),
                _ => buf.move_right_stay_on_line(),
            }),
            // The leader, and nothing else. `space` arms the chords (`space f`
            // quick-open, `space s` vault search, the note's three views, `space y`
            // the clipboard, `space d` focus mode, `space g` the graph, `space e` the
            // tree) and moves the cursor nowhere. vim binds space to `l`, and Shale
            // gives that up on purpose: a key that both starts a chord and acts on its
            // own moves the window under someone who is reaching for a binding. `l` is
            // the right motion. Space as the argument of `f `/`t ` still arrives through
            // the pending find, and `d space` still deletes through the space, because
            // those reach the find and operator tables rather than this one.
            Key::Char(' ') => self.after_space = true,
            Key::Char('w') => repeat(count, || buf.word_forward()),
            Key::Char('b') => repeat(count, || buf.word_backward()),
            Key::Char('e') => repeat(count, || buf.word_end()),
            // WORD motions: delimited by blanks only, which is what makes them the
            // right motion around Markdown markup — `W` steps over `**bold**` and
            // `[[link]]` in one go, where `w` would take three steps.
            Key::Char('W') => repeat(count, || buf.big_word_forward()),
            Key::Char('B') => repeat(count, || buf.big_word_backward()),
            Key::Char('E') => repeat(count, || buf.big_word_end()),
            Key::Char('f') | Key::Char('F') | Key::Char('t') | Key::Char('T') => {
                self.pending = Pending::Find {
                    op: None,
                    count,
                    forward: matches!(key, Key::Char('f') | Key::Char('t')),
                    inclusive: matches!(key, Key::Char('f') | Key::Char('F')),
                };
                return Outcome::Stay;
            }
            Key::Char('^') => buf.first_non_blank(view),
            Key::Char('$') => buf.line_last_char_motion(view),
            // `;` and `,` repeat the last find, forwards and backwards. The
            // inclusivity comes from the original command, so `;` after `tw` is
            // still exclusive and — sitting just before the character it is
            // looking for — does not move. That is vim's behaviour, quirk and all.
            Key::Char(';') | Key::Char(',') => {
                let Some(last) = self.last_find else {
                    return Outcome::Unhandled;
                };
                let (c, forward, inclusive) = last.replay(key == Key::Char(','));
                let start = buf.cursor();
                buf.find_char(c, forward, inclusive, count);
                if located.is_some_and(|loc| !loc.cell.contains(buf.cursor())) {
                    buf.set_cursor(start);
                }
            }
            Key::Char('G') => {
                if count > 1 {
                    buf.goto_line(count - 1);
                } else {
                    buf.buffer_end();
                }
            }
            Key::Char('g') => {
                self.pending = Pending::Goto { count };
                return Outcome::Stay;
            }
            // `"` picks the register the next operator or paste works with. The
            // double-quote text object is spelled `i"` / `a"`, which the
            // text-object path resolves before this arm is reached, so a bare `"`
            // is free to mean vim's register prefix.
            Key::Char('"') => {
                self.pending = Pending::Register { count };
                return Outcome::Stay;
            }
            Key::Char('z') => {
                self.pending = Pending::Fold;
                return Outcome::Stay;
            }
            // `]` and `[` are Shale's bracket chords: `]a` hops the agent-review
            // marker to the next pending hunk, `[a` to the previous, and `]t` / `[t`
            // move the initiative tracker's turn. Only a plain one arms the
            // chord — as the argument of `f`, `t` or an operator the bracket was
            // consumed by that pending command above, which is what keeps `f[` and
            // `di]` literal. Nothing else is bound to these keys, so arming costs a
            // key that would otherwise do nothing.
            Key::Char(']') | Key::Char('[') => {
                self.after_bracket = Some(matches!(key, Key::Char(']')));
                return Outcome::Stay;
            }
            // The one-character edits. Each of these is vim's shorthand for an
            // operator and a motion, and is spelled that way here too: `s` is `cl`,
            // `C` is `c$`, `D` is `d$`, `X` is `dh`, `S` is `cc`, `Y` is `yy`. Going
            // through the operator keeps the register, the read-only refusal and the
            // table-cell clamp in one place instead of six.
            Key::Char('r') => {
                self.pending = Pending::Replace { count };
                return Outcome::Stay;
            }
            Key::Char('~') => {
                self.switch_case(count, located, buf, view);
                return Outcome::Stay;
            }
            Key::Char('s') => {
                return self.apply_operator(Operator::Change, count, Key::Char('l'), buf, view);
            }
            Key::Char('C') => {
                return self.apply_operator(Operator::Change, count, Key::Char('$'), buf, view);
            }
            Key::Char('D') => {
                return self.apply_operator(Operator::Delete, count, Key::Char('$'), buf, view);
            }
            Key::Char('X') => {
                return self.apply_operator(Operator::Delete, count, Key::Char('h'), buf, view);
            }
            // `S` and `Y` are the linewise shorthands: the doubled operator letter is
            // exactly the linewise form `apply_operator` already implements.
            Key::Char('S') => {
                return self.apply_operator(Operator::Change, count, Key::Char('c'), buf, view);
            }
            Key::Char('Y') => {
                return self.apply_operator(Operator::Yank, count, Key::Char('y'), buf, view);
            }
            // `J` joins the line below onto this one. It is its own operator —
            // there is no motion to wait for — and the count is how many lines the
            // result spans, so `3J` takes two breaks. `.` replays it the way it
            // replays any recorded key.
            Key::Char('J') => {
                buf.join_lines(view, count);
            }
            // Operators
            Key::Char('d') | Key::Char('c') | Key::Char('y') => {
                let op = match key {
                    Key::Char('d') => Operator::Delete,
                    Key::Char('c') => Operator::Change,
                    _ => Operator::Yank,
                };
                self.pending = Pending::Operator { op, count };
                return Outcome::Stay;
            }
            Key::Char('x') => {
                let (start, end) = char_range(buf, buf.cursor(), count);
                self.register = Some(Register {
                    text: buf.text()[start..end].to_string(),
                    linewise: false,
                });
                buf.delete_range(view, start, end);
            }
            Key::Char('p') => self.paste(true, buf, view),
            Key::Char('P') => self.paste(false, buf, view),
            // Visual mode entry
            Key::Char('v') => {
                self.enter_visual(false, buf);
                return Outcome::Stay;
            }
            Key::Char('V') => {
                self.enter_visual(true, buf);
                return Outcome::Stay;
            }
            // Insert transitions
            Key::Char('i') => return Outcome::EnterInsert,
            Key::Char('a') => {
                buf.move_right();
                return Outcome::EnterInsert;
            }
            Key::Char('I') => {
                // `I` is line-wise, unlike `^` (which is screen-line).
                buf.row_first_non_blank();
                return Outcome::EnterInsert;
            }
            Key::Char('A') => {
                // Likewise `A` appends at the end of the whole row. The step off
                // the last character has to stay on the row: an empty row has no
                // last character, and a plain `move_right` would cross the
                // newline and start appending on the line below.
                buf.row_last_char_motion();
                buf.move_right_stay_on_line();
                return Outcome::EnterInsert;
            }
            Key::Char('o') => {
                buf.open_line_below(view, count);
                return Outcome::EnterInsert;
            }
            Key::Char('O') => {
                buf.open_line_above(view, count);
                return Outcome::EnterInsert;
            }
            // Undo (redo is bound to ctrl-r by the UI).
            Key::Char('u') => buf.undo(view),
            Key::Escape => buf.clear_selection(),
            // vim's "look this up", handed to the window: see [`Outcome::Hover`].
            Key::Char('K') => return Outcome::Hover,
            _ => return Outcome::Unhandled,
        }
        // Inside a cell the ordinary motions stay on the table's content: one
        // that would come to rest on padding, a pipe or outside the row steps
        // into the neighbouring cell instead. The column-edge motions stop at the
        // cell's content edges rather than the line's.
        if let Some(loc) = located {
            let cell = loc.cell;
            match key {
                Key::Char('h' | 'l' | 'w' | 'b' | 'e' | 'W' | 'B' | 'E') => {
                    if let Some(table) = tables.get(loc.table) {
                        snap_cell_motion(table, loc, key, buf);
                    }
                }
                Key::Char('0') => buf.set_cursor(cell.cursor()),
                Key::Char('^') => buf.set_cursor(cell.cursor()),
                Key::Char('$') => {
                    buf.set_cursor(if cell.start < cell.end {
                        buf.prev_char_boundary(cell.end)
                    } else {
                        cell.nav_start()
                    });
                }
                _ => {}
            }
        }
        Outcome::Stay
    }

    /// `~`: switch the case of `count` characters from the cursor, and leave the
    /// cursor on the last of them.
    ///
    /// vim's `~` is a command on its own and an operator only when 'tildeop' is set;
    /// Shale keeps the default, so `~` is the command and `g~` is the operator.
    /// Case is switched per character, which means a character whose uppercase is
    /// two characters (`ß` to `SS`) makes the line longer — the cursor ends after
    /// whatever was written, not after what was counted.
    fn switch_case(
        &self,
        count: usize,
        located: Option<Located>,
        buf: &mut Buffer,
        view: &mut ViewSlot,
    ) {
        if view.is_read_only() {
            return;
        }
        let (lo, mut hi) = char_range(buf, buf.cursor(), count);
        // A cell's pipes are not the cursor's to rewrite.
        if let Some(loc) = located {
            hi = hi.min(loc.cell.end);
        }
        if lo == hi {
            return;
        }
        let swapped: String = buf.text()[lo..hi]
            .chars()
            .map(|c| {
                if c.is_uppercase() {
                    c.to_lowercase().collect::<String>()
                } else {
                    c.to_uppercase().collect::<String>()
                }
            })
            .collect();
        buf.delete_range(view, lo, hi);
        buf.insert_at(view, lo, &swapped);
        // vim's `~` *moves* the cursor: it ends one past the last character it
        // switched, which is what lets `~` walk a word one keystroke at a time. At
        // the end of a line there is nothing past it to stand on, so the cursor
        // stays on the last character instead of stepping onto the line break.
        let after = lo + swapped.len();
        let on_line_break = buf.text()[after.min(buf.text().len())..]
            .chars()
            .next()
            .is_some_and(|c| c == '\n');
        buf.set_cursor(if after >= buf.text().len() || on_line_break {
            buf.prev_char_boundary(after)
        } else {
            after
        });
    }

    /// The `0` motion: the start of the screen line, or the first content
    /// character of the cell when the cursor is inside a table (its padding is
    /// not a place a cursor should come to rest).
    pub(super) fn zero_motion(&self, buf: &mut Buffer, view: &mut ViewSlot) {
        match table::locate(&table::tables(buf.text()), buf.cursor()) {
            Some(loc) => buf.set_cursor(loc.cell.cursor()),
            None => buf.line_start_motion(view),
        }
    }
}
