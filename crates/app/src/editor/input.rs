//! gpui's input surface for the editor: what the IME, paste and select-all see
//! (gpui works in utf-16 offsets, the buffer in utf-8 bytes), and the mouse
//! click that positions the cursor through the painted lines' hit records.

use std::ops::Range;

use gpui::{
    Bounds, Context, EntityInputHandler, MouseDownEvent, Pixels, UTF16Selection, Window, px,
};
use shale_core::vim::{Key, Mode};

use crate::line::HitLine;

use super::{EditorEvent, MarkdownEditor};

impl MarkdownEditor {
    /// The wheel turned over the note. The offset is gpui's business; what the editor
    /// reports is only that the text moved under a pointer that did not.
    pub(super) fn on_scroll_wheel(
        &mut self,
        _event: &gpui::ScrollWheelEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        cx.emit(EditorEvent::Scrolled);
    }

    pub(super) fn on_click(
        &mut self,
        event: &MouseDownEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let y = event.position.y;
        let x = event.position.x;
        // A click inside an embed's body asks to edit that embed (roadmap P4.0b), and
        // it has to be asked *before* the scan below: that scan falls through to "the
        // last line whose top is at or above y", so a click in a phantom band would
        // otherwise move the host's caret to the row above the block — a caret in the
        // wrong note, from a click that looked like it landed on the right text.
        // A click on a folded heading's marker *inside the block being edited* opens or
        // closes that section of the embedded note (ruling 16) — the same gesture the
        // host answers, and it has to be asked before the click becomes a caret move.
        if let Some(hit) = self.embed_hits.iter().find(|hit| {
            hit.fold_marker.as_ref().is_some_and(|marker| {
                let local_x = event.position.x - hit.bounds.left();
                hit.bounds.top() <= event.position.y
                    && event.position.y < hit.bounds.bottom()
                    && marker
                        .ranges
                        .iter()
                        .any(|(x0, x1)| *x0 <= local_x && local_x <= *x1)
            })
        }) {
            let row = hit.index;
            self.buffer.borrow_mut().fold_toggle_at(&mut self.slot, row);
            self.ensure_cursor_visible();
            cx.notify();
            return;
        }
        // A session-linked chip inside the block being edited (roadmap P7.10 M4,
        // EDGE-C12): the band wins over the caret exactly as it does on the host's
        // rows — the gesture is about the box, not about where to type (ruling I).
        // The chip's ranges are bytes of the embedded buffer, and while a block is
        // entered that buffer *is* `self.buffer`, so the host's click handler
        // applies verbatim one buffer over: same identity rule, same re-check.
        if let Some(hit) = self.embed_hits.iter().find(|hit| {
            hit.gm.as_ref().is_some_and(|p| {
                let local_x = event.position.x - hit.bounds.left();
                hit.bounds.top() <= event.position.y
                    && event.position.y < hit.bounds.bottom()
                    && p.band.0 <= local_x
                    && local_x <= p.band.1
            })
        }) {
            let chip = hit.gm.as_ref().expect("found above").chip.clone();
            self.on_gm_chip(&chip, false, cx);
            return;
        }
        // A session-linked chip on a phantom row (roadmap P7.10 M4, EDGE-C11):
        // these pixels are a picture of another note's row, so the payload is
        // addressed to that note, not to this buffer. The copy is this editor's
        // own work — the clipboard needs no buffer — but the tick belongs to a
        // buffer this view is not holding, so it goes to the window, which
        // resolves the note through the registry. Asked before the embed-entry
        // scan, because the chip band sits on top of the row it hangs off: a
        // click there means the chip, the same way a door inside a table grid
        // answers for its cell and not the row's whole band.
        let carried = self
            .phantom_hits
            .borrow()
            .iter()
            .find(|hit| {
                hit.gm.as_ref().is_some_and(|band| {
                    let local_x = event.position.x - hit.bounds.left();
                    hit.bounds.top() <= event.position.y
                        && event.position.y < hit.bounds.bottom()
                        && band.band.0 <= local_x
                        && local_x <= band.band.1
                })
            })
            .and_then(|hit| hit.gm.as_ref())
            .map(|band| band.action.clone());
        if let Some(action) = carried {
            match action {
                crate::line::GmAction::Copy { label, copy } => {
                    cx.write_to_clipboard(gpui::ClipboardItem::new_string(copy));
                    cx.emit(EditorEvent::ChipSaid(format!("copied {label}")));
                }
                crate::line::GmAction::Tick {
                    path,
                    row,
                    digits,
                    value,
                    max,
                    title,
                } => {
                    cx.emit(EditorEvent::ChipTick {
                        path,
                        tick: crate::line::CounterTick {
                            row,
                            digits,
                            value,
                            max,
                            title,
                            down: false,
                        },
                    });
                }
            }
            return;
        }
        // Inside the block being edited, a click is an ordinary click in a note: it
        // moves the caret to the character under the pointer, in the embedded buffer.
        if let Some(offset) = self.embed_offset_at(event.position) {
            self.buffer.borrow_mut().set_cursor(offset);
            self.ensure_cursor_visible();
            cx.notify();
            return;
        }
        // Ruling Q3: clicking the host's own text while inside an embed is an exit.
        // It happens *before* the scan below, because the scan produces offsets into
        // the host — while the caret is inside an embed, `self.buffer` is the other
        // note's, and a caret set from those offsets would land somewhere in the wrong
        // note entirely.
        if self.entered.is_some() {
            self.exit_embed(None, cx);
        }
        if let Some(origin) = self.origin_at(event.position) {
            cx.emit(EditorEvent::EnterEmbedAt {
                path: origin.path,
                row: origin.row,
            });
            return;
        }
        // A badge row names a note it did not paint — an embed past the depth cap, one
        // already on the chain, or a section that stopped resolving. Clicking it opens
        // that note in the tab, the same door `gd` on the `![[…]]` row opens, because a
        // caption the reader can only read is a dead end (roadmap P4.0a, leftover #1).
        if let Some(embed) = self.door_at(event.position) {
            cx.emit(EditorEvent::FollowLink {
                target: embed.target,
                anchor: embed.anchor,
            });
            return;
        }
        // Find the display line containing y (or the closest one above it).
        let mut best: Option<&HitLine> = None;
        for hit in &self.hit_lines {
            if hit.bounds.top() <= y && y < hit.bounds.bottom() {
                best = Some(hit);
                break;
            }
            if best.is_none() && hit.bounds.top() <= y {
                best = Some(hit);
            }
        }
        if let Some(hit) = best {
            let local_x = x - hit.bounds.left();
            // A click on a folded heading's marker opens the section again (or
            // closes it while it is open) instead of moving the cursor. The marker is
            // in two places — the gutter, left of the line's content edge, and after
            // its text — and `local_x` is negative in the gutter, which is why the
            // ranges are stored relative to the line rather than as one span.
            if hit.fold_marker.as_ref().is_some_and(|m| {
                m.ranges
                    .iter()
                    .any(|(x0, x1)| *x0 <= local_x && local_x <= *x1)
            }) {
                let row = self.buffer.borrow().row_col(hit.start).0;
                self.buffer.borrow_mut().fold_toggle_at(&mut self.slot, row);
                self.ensure_cursor_visible();
                cx.notify();
                return;
            }
            // A click on either `---` of a properties block folds the block, and the
            // caret stays where it was: the gesture is about the block, not about
            // where to type. Either fence is a handle because the bottom one is what
            // a reader reaches for when the block sits under their eyes; the fold
            // itself is the region the opening fence owns, so both clicks land on the
            // same decision rather than two.
            let row = self.buffer.borrow().row_col(hit.start).0;
            if self.frontmatter_fence_row(row) {
                self.buffer.borrow_mut().fold_toggle_at(&mut self.slot, row);
                self.ensure_cursor_visible();
                cx.notify();
                return;
            }
            // A session-linked chip (roadmap P7.10): a click on the painted band
            // acts on the chip, not on the caret — the fold marker set the
            // precedent that the gesture is about the thing clicked (chips-plan
            // ruling I). The band and the payload both come from the paint's own
            // record, so the click cannot land on a counter the screen is not
            // showing; the payload is re-checked against the buffer before a byte
            // is spliced, because a range is never reused across an edit (EDGE-C1).
            if let Some(painted) = hit
                .gm
                .as_ref()
                .filter(|p| p.band.0 <= local_x && local_x <= p.band.1)
            {
                // Cloned out first: the hit record belongs to `self`, and the click
                // acts on `self`.
                let chip = painted.chip.clone();
                self.on_gm_chip(&chip, false, cx);
                return;
            }
            // A table's rule line is painted on the edge of a row that is, so a
            // click there already belongs to that row; the delimiter row it
            // stands for has no display line of its own unless the cursor is on
            // it or on the header, in which case clicking its text is correct.
            let offset = hit.offset_for_x(local_x);
            if event.modifiers.control {
                self.refresh_caret_links();
                if self.link_at(offset).is_some() {
                    self.follow_link_at(offset, cx);
                    return;
                }
            }
            // A click in visual mode extends the selection from its anchor. The
            // anchor is read out first: a `Ref` held across the `match` would still
            // be borrowing the buffer when the arms ask to change it.
            let anchor = match self.vim.mode() {
                Mode::Visual | Mode::VisualLine => self.buffer.borrow().selection().map(|(a, _)| a),
                _ => None,
            };
            match anchor {
                Some(anchor) => self.buffer.borrow_mut().set_selection(anchor, offset),
                None => self.buffer.borrow_mut().set_cursor(offset),
            }
            cx.notify();
        }
    }

    /// The click a session-linked chip answers (roadmap P7.10).
    ///
    /// The counter's tick splices the value's digits in place — one undo group,
    /// the caret unmoved, and the vim `.` register untouched, because the edit
    /// never passes through the vim engine (EDGE-C5). `down` says which way the
    /// click walked it: left-click increments by one and stops at the maximum;
    /// right-click decrements and stops at zero (user ask, 2026-12-07, widening
    /// chips-plan ruling B — the right button was doing nothing anywhere in the
    /// app, so the gesture was free). Past either end the bar would lie, and the
    /// receipt says so rather than swallowing the click.
    ///
    /// The cue's copy hands over the payload the core scan chose (ruling G′):
    /// the callout's body when it says anything — so the GM can park a song link
    /// inside the box and click it out — and the header's title otherwise. A cue
    /// with neither has nothing to copy, and the click says nothing (ruling F).
    pub(super) fn on_gm_chip(
        &mut self,
        chip: &crate::line::GmChip,
        down: bool,
        cx: &mut Context<Self>,
    ) {
        use crate::line::GmChip;
        match chip {
            GmChip::Cue(cue) => {
                let Some(copy) = cue.copy.clone() else {
                    return;
                };
                let label = cue
                    .title
                    .clone()
                    .unwrap_or_else(|| copy.lines().next().unwrap_or("").to_string());
                cx.write_to_clipboard(gpui::ClipboardItem::new_string(copy));
                cx.emit(EditorEvent::ChipSaid(format!("copied {label}")));
            }
            GmChip::Counter(counter) => {
                let name = counter.title.clone().unwrap_or_else(|| "counter".into());
                // EDGE-C1: the record belongs to the text that was painted. If the
                // buffer moved under it — an agent write, a disk reload, another
                // window — the digits are not where the record says they are, and
                // the click does nothing rather than splice a wrong range.
                let fresh = {
                    let buffer = self.buffer.borrow();
                    let text = buffer.text();
                    text.get(counter.value_range.0..counter.row_end)
                        .is_some_and(|row| {
                            shale_core::chips::counter_line(row).is_some_and(
                                |(value, digits, max)| {
                                    digits.start == 0
                                        && value == counter.value
                                        && max == counter.max
                                        && counter.value_range.1
                                            == counter.value_range.0 + digits.end
                                },
                            )
                        })
                };
                if !fresh {
                    cx.emit(EditorEvent::ChipSaid(format!(
                        "{name}: the note changed under the chip — click again"
                    )));
                    return;
                }
                if down {
                    // Right-click winds back (ruling B widened): no maximum is
                    // involved going down, and it stops at zero — below zero the
                    // number is a different grammar than the scan reads.
                    if counter.value <= 0 {
                        cx.emit(EditorEvent::ChipSaid(format!(
                            "{name} is empty — edit the number to wind it up"
                        )));
                        return;
                    }
                    let moved = counter.value - 1;
                    let edits = [(
                        counter.value_range.0,
                        counter.value_range.1,
                        moved.to_string(),
                    )];
                    match self.apply_tracker_edits(&edits, cx) {
                        Ok(()) => cx.emit(EditorEvent::ChipSaid(format!(
                            "{name}: {} → {moved}",
                            counter.value
                        ))),
                        Err(reason) => cx.emit(EditorEvent::ChipSaid(reason)),
                    }
                    return;
                }
                if counter.max <= 0 {
                    // EDGE-C4: no maximum to tick toward. Said, not swallowed.
                    cx.emit(EditorEvent::ChipSaid(format!(
                        "{name}: no maximum to tick toward"
                    )));
                    return;
                }
                if counter.value >= counter.max {
                    cx.emit(EditorEvent::ChipSaid(format!(
                        "{name} is full — edit the number to wind it back"
                    )));
                    return;
                }
                let moved = counter.value + 1;
                let edits = [(
                    counter.value_range.0,
                    counter.value_range.1,
                    moved.to_string(),
                )];
                match self.apply_tracker_edits(&edits, cx) {
                    Ok(()) => cx.emit(EditorEvent::ChipSaid(format!(
                        "{name}: {} → {moved}",
                        counter.value
                    ))),
                    Err(reason) => cx.emit(EditorEvent::ChipSaid(reason)),
                }
            }
        }
    }

    /// The session-linked chip band under a point, on rows that carry byte
    /// ranges into *this* buffer: the entered block's lines first (they sit on
    /// top), then the host's own lines. The right-click arm and the hover cursor
    /// read the same paint records as the left-click arms, so "the hand appears
    /// there" and "the click answers there" cannot drift apart.
    fn gm_chip_under(&self, position: gpui::Point<Pixels>) -> Option<crate::line::GmChip> {
        let covers = |bounds: &Bounds<Pixels>, band: &(Pixels, Pixels)| {
            let local_x = position.x - bounds.left();
            bounds.top() <= position.y
                && position.y < bounds.bottom()
                && band.0 <= local_x
                && local_x <= band.1
        };
        if let Some(hit) = self.embed_hits.iter().find(|hit| {
            hit.gm
                .as_ref()
                .is_some_and(|p| covers(&hit.bounds, &p.band))
        }) {
            return hit.gm.as_ref().map(|p| p.chip.clone());
        }
        self.hit_lines
            .iter()
            .find(|hit| {
                hit.gm
                    .as_ref()
                    .is_some_and(|p| covers(&hit.bounds, &p.band))
            })
            .map(|hit| hit.gm.as_ref().expect("found above").chip.clone())
    }

    /// A phantom row's chip band under a point, with its cross-note action —
    /// the same record the left-click arm reads (EDGE-C11).
    fn gm_action_under(&self, position: gpui::Point<Pixels>) -> Option<crate::line::GmAction> {
        self.phantom_hits
            .borrow()
            .iter()
            .find(|hit| {
                hit.gm.as_ref().is_some_and(|band| {
                    let local_x = position.x - hit.bounds.left();
                    hit.bounds.top() <= position.y
                        && position.y < hit.bounds.bottom()
                        && band.band.0 <= local_x
                        && local_x <= band.band.1
                })
            })
            .and_then(|hit| hit.gm.as_ref())
            .map(|band| band.action.clone())
    }

    /// Does the chip under the pointer answer a left click? A counter always
    /// does (even past either end it *says* something); a cue only when it has
    /// a payload to copy (ruling F). This is the hover cursor's question — the
    /// hand must not promise a click that stays silent.
    pub(super) fn gm_answers_left(&self, position: gpui::Point<Pixels>) -> bool {
        if let Some(chip) = self.gm_chip_under(position) {
            return match chip {
                crate::line::GmChip::Counter(_) => true,
                crate::line::GmChip::Cue(cue) => cue.copy.is_some(),
            };
        }
        if let Some(action) = self.gm_action_under(position) {
            return match action {
                crate::line::GmAction::Copy { .. } | crate::line::GmAction::Tick { .. } => true,
            };
        }
        false
    }

    /// The right button's answer (2026-12-07): on a counter band it winds the
    /// number back one; everywhere else it stays silent, as it has always been.
    /// A cue band answers nothing to the right button — copying is a left-hand
    /// gesture — and the click is still consumed there, so a right-click on the
    /// bar never reads as a click on the row behind it.
    pub(super) fn on_right_click(
        &mut self,
        event: &MouseDownEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(chip) = self.gm_chip_under(event.position) {
            if matches!(chip, crate::line::GmChip::Counter(_)) {
                self.on_gm_chip(&chip, true, cx);
            }
            return;
        }
        if let Some(action) = self.gm_action_under(event.position)
            && let crate::line::GmAction::Tick {
                path,
                row,
                digits,
                value,
                max,
                title,
            } = action
        {
            cx.emit(EditorEvent::ChipTick {
                path,
                tick: crate::line::CounterTick {
                    row,
                    digits,
                    value,
                    max,
                    title,
                    down: true,
                },
            });
        }
    }

    // ----- utf16 <-> utf8 helpers (gpui input uses utf16 offsets) --------

    fn offset_from_utf16(&self, offset: usize) -> usize {
        let mut utf8_offset = 0;
        let mut utf16_count = 0;
        for ch in self.buffer.borrow().text().chars() {
            if utf16_count >= offset {
                break;
            }
            utf16_count += ch.len_utf16();
            utf8_offset += ch.len_utf8();
        }
        utf8_offset
    }

    fn offset_to_utf16(&self, offset: usize) -> usize {
        let mut utf16_offset = 0;
        let mut utf8_count = 0;
        for ch in self.buffer.borrow().text().chars() {
            if utf8_count >= offset {
                break;
            }
            utf8_count += ch.len_utf8();
            utf16_offset += ch.len_utf16();
        }
        utf16_offset
    }
}

impl EntityInputHandler for MarkdownEditor {
    fn text_for_range(
        &mut self,
        range_utf16: Range<usize>,
        actual_range: &mut Option<Range<usize>>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<String> {
        let start = self.offset_from_utf16(range_utf16.start);
        let end = self.offset_from_utf16(range_utf16.end);
        actual_range.replace(range_utf16);
        Some(self.buffer.borrow().text()[start..end].to_string())
    }

    fn selected_text_range(
        &mut self,
        _ignore_disabled_input: bool,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        let cursor = self.buffer.borrow().cursor();
        let range = match self.buffer.borrow().selection() {
            Some((a, h)) => (a, h),
            None => (cursor, cursor),
        };
        Some(UTF16Selection {
            range: self.offset_to_utf16(range.0)..self.offset_to_utf16(range.1),
            reversed: false,
        })
    }

    fn marked_text_range(
        &self,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Range<usize>> {
        None
    }

    fn unmark_text(&mut self, _window: &mut Window, _cx: &mut Context<Self>) {}

    fn replace_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        new_text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // Normal and visual mode swallow typed input, except for the literal
        // argument of a half-typed command (`fr`, `diw`): unbound characters
        // never become actions, they arrive here. That check comes before the
        // read-only guard because the argument is not an edit — a note in preview
        // still has to answer `y i #`, whose scope letter is not in the keymap and
        // so reaches the engine exactly this way.
        if self.vim.mode() != Mode::Insert {
            if self.vim.waiting_for_literal()
                && let Some(c) = new_text.chars().next()
                && new_text.chars().count() == 1
            {
                self.normal(Key::Char(c), window, cx);
            }
            return;
        }
        // A read-only buffer (preview mode) refuses text, and refuses it before
        // the selection is even touched. The buffer would have ignored the insert
        // either way; answering here is what keeps a keystroke that changed
        // nothing from marking the note dirty.
        if self.slot.is_read_only() {
            return;
        }
        if let Some(range) = range_utf16 {
            let start = self.offset_from_utf16(range.start);
            let end = self.offset_from_utf16(range.end);
            self.buffer.borrow_mut().set_selection(start, end);
        }
        self.buffer.borrow_mut().insert(&self.slot, new_text);
        self.insert_edit(new_text, cx);
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        new_text: &str,
        _new_selected_range_utf16: Option<Range<usize>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.replace_text_in_range(range_utf16, new_text, window, cx);
    }

    fn bounds_for_range(
        &mut self,
        range_utf16: Range<usize>,
        _bounds: Bounds<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let start = self.offset_from_utf16(range_utf16.start);
        let index = self.buffer.borrow().display_index_for(&self.slot, start);
        let hit = self.hit_lines.iter().find(|h| h.index == index)?;
        let x = hit.x_for_offset(start);
        Some(Bounds::from_corners(
            gpui::point(hit.bounds.left() + x, hit.bounds.top()),
            gpui::point(hit.bounds.left() + x + px(8.), hit.bounds.bottom()),
        ))
    }

    fn character_index_for_point(
        &mut self,
        point: gpui::Point<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<usize> {
        let hit = self
            .hit_lines
            .iter()
            .find(|h| h.bounds.top() <= point.y && point.y < h.bounds.bottom())?;
        let offset = hit.offset_for_x(point.x - hit.bounds.left());
        Some(self.offset_to_utf16(offset))
    }
}
