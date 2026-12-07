//! The initiative tracker's door into the buffer (roadmap P7.1).
//!
//! Every verb here is the same three steps, and the shape is not an accident: read the
//! text as it stands, ask [`shale_core::initiative`] what edits answer the verb, splice
//! those edits in **one undo group**. The tracker owns no state — the turn is a `>` in a
//! cell, the round is a `round:` property — so there is nothing here to keep in sync,
//! nothing to invalidate, and nothing a `u` can miss.
//!
//! The core answers byte ranges for the text it was handed, so the ranges are read and
//! applied while that same borrow is live: a verb never holds a `Fight` across an edit.
//! Each verb is one undo group and skips the vim `.` register (ruling 9) — replaying
//! `:damage 14` would hit whatever row the caret has since moved to.

use gpui::Context;
use shale_core::initiative::{self, Direction, Edit, Fight};

use super::{MarkdownEditor, View};

/// What a verb did to the buffer, and what it is worth saying about it.
pub(crate) struct Done {
    /// The status line's words: who is up, what the number became.
    pub(crate) said: String,
}

impl MarkdownEditor {
    /// Whether the caret stands in an initiative table — the mode's whole test (ruling
    /// 1), asked the way the paint asks it: once per frame, over the tables the frame
    /// already parsed.
    pub(crate) fn in_initiative_table(&self) -> bool {
        let buffer = self.buffer.borrow();
        Fight::at(buffer.text(), buffer.cursor()).is_some()
    }

    /// `]t` / `[t`: walk the turn marker one row, ticking the conditions of the row the
    /// turn left in the same undo group (ruling 7).
    pub(crate) fn tracker_turn(
        &mut self,
        dir: Direction,
        cx: &mut Context<Self>,
    ) -> Result<Done, String> {
        let (edits, said) = {
            let buffer = self.buffer.borrow();
            let text = buffer.text();
            let fight = match Fight::at(text, buffer.cursor()) {
                Some(fight) => fight,
                None => return Err("the caret is not in an initiative table".to_string()),
            };
            let from = fight.turn_row(text);
            let to = match fight.next_row(from, dir) {
                Some(to) => to,
                None => return Err("the table has no rows to walk".to_string()),
            };
            let answer = fight.move_turn(text, from, to);
            let name = fight.name_at(text, to).unwrap_or_default();
            let said = if name.is_empty() {
                "the turn moved".to_string()
            } else {
                format!("{name} is up")
            };
            let said = match (from, answer.ticked) {
                (Some(_), Some(_)) if !name.is_empty() => format!("{said}; conditions ticked"),
                _ => said,
            };
            (answer.edits, said)
        };
        self.apply_tracker_edits(&edits, cx)?;
        Ok(Done { said })
    }

    /// `:damage n` / `:heal n`: move the marked row's HP cell (ruling 6). Damage may go
    /// below zero — in the 2014 rules that is a real number, not a clamp.
    pub(crate) fn tracker_hp(
        &mut self,
        amount: Option<i64>,
        damaging: bool,
        cx: &mut Context<Self>,
    ) -> Result<Done, String> {
        let Some(amount) = amount else {
            let word = if damaging { "damage" } else { "heal" };
            return Err(format!("say how much \u{2014} :{word} 8"));
        };
        let (edits, said) = {
            let buffer = self.buffer.borrow();
            let text = buffer.text();
            let fight = match Fight::at(text, buffer.cursor()) {
                Some(fight) => fight,
                None => return Err("the caret is not in an initiative table".to_string()),
            };
            let Some(column) = fight.columns.hp else {
                return Err("the table has no HP column".to_string());
            };
            let Some(row) = fight.turn_row(text) else {
                return Err("no one's turn — ]t to pick a turn".to_string());
            };
            let Some(cell) = fight.cell_of(row, Some(column)) else {
                return Err("the marked row has no HP cell".to_string());
            };
            let mark = initiative::mark_len_in(text, cell).unwrap_or(0);
            let body = &initiative::cell_text(text, cell)[mark..];
            let hp = match initiative::read_hp(body) {
                Some(hp) => hp,
                None => return Err(format!("`{}` is not a hit-point number", body.trim())),
            };
            let moved = if damaging {
                hp.current - amount
            } else {
                let healed = hp.current + amount;
                match hp.max {
                    Some(max) => healed.min(max),
                    None => healed,
                }
            };
            let name = fight.name_at(text, row).unwrap_or_default();
            let said = format!(
                "{}: {} \u{2192} {}",
                if name.is_empty() { "hp" } else { &name },
                hp.current,
                moved
            );
            let written = initiative::write_hp(initiative::Hp {
                current: moved,
                max: hp.max,
            });
            (vec![(cell.start + mark, cell.end, written)], said)
        };
        self.apply_tracker_edits(&edits, cx)?;
        Ok(Done { said })
    }

    /// `:condition name [n]`: set, count, or clear one entry on the marked row.
    pub(crate) fn tracker_condition(
        &mut self,
        name: Option<&str>,
        count: Option<i64>,
        cx: &mut Context<Self>,
    ) -> Result<Done, String> {
        let Some(name) = name else {
            return Err("say which condition \u{2014} :condition prone 2".to_string());
        };
        let (edits, said) = {
            let buffer = self.buffer.borrow();
            let text = buffer.text();
            let fight = match Fight::at(text, buffer.cursor()) {
                Some(fight) => fight,
                None => return Err("the caret is not in an initiative table".to_string()),
            };
            let Some(column) = fight.columns.conditions else {
                return Err("the table has no Conditions column".to_string());
            };
            let Some(row) = fight.turn_row(text) else {
                return Err("no one's turn — ]t to pick a turn".to_string());
            };
            let Some(cell) = fight.cell_of(row, Some(column)) else {
                return Err("the marked row has no Conditions cell".to_string());
            };
            let mark = initiative::mark_len_in(text, cell).unwrap_or(0);
            let body = &initiative::cell_text(text, cell)[mark..];
            let new = initiative::set_condition(body, name, count);
            if new == body {
                return Err(if count.is_none() {
                    format!("`{name}` is not on that row")
                } else {
                    "already written that way".to_string()
                });
            }
            let who = fight.name_at(text, row).unwrap_or_default();
            let said = match count {
                Some(n) => format!("{}: {name} {n}", if who.is_empty() { "row" } else { &who }),
                None => format!(
                    "{}: {name} cleared",
                    if who.is_empty() { "row" } else { &who }
                ),
            };
            (vec![(cell.start + mark, cell.end, new)], said)
        };
        self.apply_tracker_edits(&edits, cx)?;
        Ok(Done { said })
    }

    /// `:round` / `:round n`: the note's round property (ruling 4). Bare advances; a
    /// number says what the round is.
    pub(crate) fn tracker_round(
        &mut self,
        to: Option<i64>,
        cx: &mut Context<Self>,
    ) -> Result<Done, String> {
        let (edits, said) = {
            let buffer = self.buffer.borrow();
            let text = buffer.text();
            if Fight::at(text, buffer.cursor()).is_none() {
                return Err("the caret is not in an initiative table".to_string());
            }
            let next = match (initiative::round(text), to) {
                (_, Some(n)) => n,
                (initiative::Round::At(n), None) => n + 1,
                (initiative::Round::Missing, None) => 1,
                (initiative::Round::Unreadable(value), None) => {
                    return Err(format!("`round: {value}` is not a number"));
                }
            };
            (
                vec![initiative::set_round(text, next)?],
                format!("round {next}"),
            )
        };
        self.apply_tracker_edits(&edits, cx)?;
        Ok(Done { said })
    }

    /// `:inspect`: the marked row's statblock, as one embed line under the table
    /// (ruling 8). Rewritten rather than stacked, so a second `:inspect` on another row
    /// moves the line instead of adding one.
    pub(crate) fn tracker_inspect(&mut self, cx: &mut Context<Self>) -> Result<Done, String> {
        let (edits, said) = {
            let buffer = self.buffer.borrow();
            let text = buffer.text();
            let fight = match Fight::at(text, buffer.cursor()) {
                Some(fight) => fight,
                None => return Err("the caret is not in an initiative table".to_string()),
            };
            let Some(row) = fight.turn_row(text) else {
                return Err("no one's turn — ]t to pick a turn".to_string());
            };
            let line = fight.statblock_line(text, row)?;
            (
                vec![fight.statblock_edit(text, &line)],
                format!("inspecting {line}"),
            )
        };
        self.apply_tracker_edits(&edits, cx)?;
        Ok(Done { said })
    }

    /// `:sort`: generate the initiative order (ruling 11). The rows move and the `Pos`
    /// column is written to match; the caret follows the combatant it was standing on,
    /// because a caret left at its old byte offset is a caret on a different row.
    pub(crate) fn tracker_sort(&mut self, cx: &mut Context<Self>) -> Result<Done, String> {
        if self.view == View::Preview {
            return Err("preview has no caret \u{2014} :live to run the tracker".to_string());
        }
        let (edits, said, landing) = {
            let buffer = self.buffer.borrow();
            let text = buffer.text();
            let caret = buffer.cursor();
            let fight = match Fight::at(text, caret) {
                Some(fight) => fight,
                None => return Err("the caret is not in an initiative table".to_string()),
            };
            let moved = fight.sort_rows(text)?;
            if moved.moved() == 0 {
                return Err("already in initiative order".to_string());
            }
            // The caret rides the row it was on. The sort rewrites lines in place, so
            // the *line number* the row moved to is stable while its byte offset is
            // not — which is why the caret is carried as a (line, column) pair and
            // turned back into an offset against the text after the edits.
            let landing = fight.table.row_at(caret).and_then(|row| {
                let to = moved.row_for(row)?;
                Some(fight.table.rows.get(to)?.row)
            });
            let landing = landing.map(|line| (line, buffer.row_col(caret).1));
            (
                moved.edits.clone(),
                format!("sorted {} rows by initiative", moved.moved()),
                landing,
            )
        };
        self.apply_tracker_edits(&edits, cx)?;
        if let Some((line, col)) = landing {
            let at = self.buffer.borrow().offset_of(line, col);
            self.buffer.borrow_mut().set_cursor(at);
        }
        Ok(Done { said })
    }

    /// Splice one verb's answer into the buffer: one undo group, dirty, and refused
    /// without a word if the buffer is read-only (EDGE-I12). The edits arrive highest
    /// offset first, which is what lets them be applied in order.
    pub(crate) fn apply_tracker_edits(
        &mut self,
        edits: &[Edit],
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        if self.view == View::Preview {
            return Err("preview has no caret \u{2014} :live to run the tracker".to_string());
        }
        if edits.is_empty() {
            return Ok(());
        }
        let before = self.buffer.borrow().change_id();
        // A verb acts on the marked row, not on the caret — and it must not *move* the
        // caret either. `:round` writes into the frontmatter above the table, and a caret
        // left where the bytes were is a caret outside the table: the next verb would
        // refuse a fight the GM is still standing in. So the caret is carried across the
        // edit by the amount the edits before it shifted the text.
        let caret = self.buffer.borrow().cursor();
        let shift: isize = edits
            .iter()
            .filter(|(_, end, _)| *end <= caret)
            .map(|(start, end, new)| new.len() as isize - (end - start) as isize)
            .sum();
        {
            let mut buffer = self.buffer.borrow_mut();
            buffer.begin_undo_group();
            for (start, end, new) in edits {
                buffer.delete_range(&self.slot, *start, *end);
                if !new.is_empty() {
                    buffer.insert_at(&self.slot, *start, new);
                }
            }
            buffer.end_undo_group();
        }
        if self.buffer.borrow().change_id() != before {
            let len = self.buffer.borrow().text().len();
            let moved = (caret as isize + shift).clamp(0, len as isize) as usize;
            self.buffer.borrow_mut().set_cursor(moved);
        }
        if self.buffer.borrow().change_id() == before {
            return Err("this buffer is read-only".to_string());
        }
        self.mark_dirty(cx);
        cx.notify();
        Ok(())
    }

    /// Tick a counter named by a phantom row's payload (roadmap P7.10 M4,
    /// EDGE-C11): the click landed on a picture of one of this editor's rows,
    /// and the window resolved the note through the registry to this tab. The
    /// payload's `digits` are a column range within `row` — not buffer bytes,
    /// because the payload was addressed across notes — and the re-check is the
    /// same grammar the paint used, run against the current text: a payload is
    /// never reused across an edit (EDGE-C1). The receipt comes back for the
    /// window to say; the edit itself rides `apply_tracker_edits`, so the
    /// dirty-dot and `:w` fan-out bookkeeping is the ordinary one. `down` says
    /// which way the click walked it: left-click winds up to the maximum,
    /// right-click back to zero (ruling B widened, 2026-12-07).
    pub(crate) fn tick_counter_at(
        &mut self,
        tick: crate::line::CounterTick,
        cx: &mut Context<Self>,
    ) -> String {
        let crate::line::CounterTick {
            row,
            digits,
            value,
            max,
            title,
            down,
        } = tick;
        let name = title.unwrap_or_else(|| "counter".into());
        // The same freshness rule as the host's chips (EDGE-C1), stated in the
        // only terms a phantom payload can carry: the row and the columns. The
        // slice from the digits to the row's end must still read as a counter
        // row of the same value and maximum — the `> ` prefix sits before the
        // digits, which is why the slice starts at them, exactly as the host's
        // re-check starts at `value_range.0`.
        let fresh = {
            let buffer = self.buffer.borrow();
            let text = buffer.text();
            let (line_start, line_end) = (buffer.line_start(row), buffer.line_end(row));
            text.get(line_start + digits.0..line_end)
                .is_some_and(|tail| {
                    shale_core::chips::counter_line(tail.trim_end()).is_some_and(|(v, range, m)| {
                        v == value
                            && m == max
                            && range.start == 0
                            && range.end == digits.1 - digits.0
                    })
                })
        };
        if !fresh {
            return format!("{name}: the note changed under the chip \u{2014} click again");
        }
        if down {
            // Right-click winds the counter back (user ask, 2026-12-07, widening
            // chips-plan ruling B). No maximum is involved going down, and it
            // stops at zero: below zero the number would be a different grammar
            // than the scan reads, so winding further is editing the text.
            if value <= 0 {
                return format!("{name} is empty \u{2014} edit the number to wind it up");
            }
            let moved = value - 1;
            let line_start = self.buffer.borrow().line_start(row);
            let edits = [(
                line_start + digits.0,
                line_start + digits.1,
                moved.to_string(),
            )];
            return match self.apply_tracker_edits(&edits, cx) {
                Ok(()) => format!("{name}: {value} \u{2192} {moved}"),
                Err(reason) => reason,
            };
        }
        if max <= 0 {
            return format!("{name}: no maximum to tick toward");
        }
        if value >= max {
            return format!("{name} is full \u{2014} edit the number to wind it back");
        }
        let moved = value + 1;
        let line_start = self.buffer.borrow().line_start(row);
        let edits = [(
            line_start + digits.0,
            line_start + digits.1,
            moved.to_string(),
        )];
        match self.apply_tracker_edits(&edits, cx) {
            Ok(()) => format!("{name}: {value} \u{2192} {moved}"),
            Err(reason) => reason,
        }
    }
}
