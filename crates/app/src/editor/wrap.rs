//! The frame's wrap model: which markdown markers a row hides, what is left of
//! the row once they are gone, and where each row breaks into display lines.
//!
//! This is the part of the editor that has to agree exactly with the paint: the
//! buffer is handed the same break points the line elements draw, so vim's `j`
//! and `k` step over wrapped rows and over hidden markers the way the user sees
//! them.

use gpui::{IndentAdjustment, LineFragment, LineWrapperHandle, Pixels, px};
use shale_core::mdlayout;
use shale_core::mdstyle::{CalloutKind, Style, StyleSpan};
use shale_core::table::Table;

use crate::line::{DisplayLine, FM_BAND, FM_BOTTOM, FM_BROKEN, FM_TOP};
use crate::preview::PieceMap;
use crate::theme;

use super::{MarkdownEditor, View};

/// How a buffer row will be presented, derived from its markdown style spans.
/// The wrap model has to measure a row with the face and size it will be painted
/// with, or the break points stop matching what the user sees.
#[derive(Clone, Copy, Default)]
pub(super) struct RowStyle {
    /// The row is painted with a face wider than the regular one (a heading,
    /// strong or quoted text).
    pub(super) wide: bool,
    /// The largest heading level on the row; 0 is body text.
    pub(super) heading: u8,
    /// The row belongs to a fenced code block, which gets a full-width
    /// background.
    pub(super) block: bool,
    /// The row is a thematic break (`---`, `***`, `___`), which is drawn as a
    /// rule across the editor instead of as its dashes.
    pub(super) rule: bool,
    /// The row is part of an Obsidian callout (`> [!type]`), whose box the line
    /// element paints behind the text. The kind decides the accent colour.
    pub(super) callout: Option<CalloutKind>,
    /// The row is a callout's **header** — the `> [!type]` line, which the scanner
    /// marks with `Style::CalloutTitle`. The callout mark is drawn once, here, rather
    /// than on every row of the box, or the gutter would become a stripe of glyphs.
    pub(super) callout_head: bool,
    /// The row is inside a properties block. Bits: `FM_BAND` — paint the band;
    /// `FM_TOP`/`FM_BOTTOM` — this row is the block's first/last, so the boundary
    /// hairline is drawn on its top/bottom edge; `FM_BROKEN` — the parser refused
    /// this block, which turns the boundary to the error colour.
    pub(super) frontmatter: u8,
}

/// Which line wrapper a row needs: one per heading level, regular and wide face.
fn wrapper_index(row: RowStyle) -> usize {
    row.heading as usize * 2 + usize::from(row.wide)
}

/// Cached soft-wrap boundaries for one buffer row, together with everything
/// the measurement was a function of: the painted text, the wrapper's face
/// and size, and (one level up) the wrap width. A row is re-measured when any
/// of those move — style changes under unchanged bytes as often as bytes move
/// under the cursor.
pub(super) struct CachedRow {
    /// The row was collapsed (drawn as no line at all) when this was measured,
    /// so its empty list of starts must not be reused once it is visible again.
    collapsed: bool,
    /// The row was drawn as one line whatever its width (a table row, or a row
    /// painted as an embedded image), so it was never measured for breaks.
    no_wrap: bool,
    /// Which wrapper (face and size) measured this row. Style can move under
    /// unchanged bytes — an eaten `**` cascades bold across the rest of the
    /// note — and a different wrapper means different break points.
    widx: usize,
    /// The painted text exactly as measured: markers hidden, quotes redrawn.
    /// Same painted text, same wrapper, same width, same break points; the
    /// buffer's change id cannot be the key — it moves on every keystroke,
    /// and re-measuring the whole note for one character made typing cost
    /// every row in it.
    visible: Box<str>,
    /// Where the row's display lines start, as byte offsets from the row's own
    /// start (beginning with 0 for the row itself). Relative, not absolute:
    /// an edit above the row shifts it left, and absolute offsets would carry
    /// the stale shift through the text comparison.
    starts: Vec<usize>,
}
/// What a buffer row is painted from: the note ranges live preview leaves
/// visible, and the characters drawn as something else. They travel together
/// because the wrap model has to measure exactly the string the frame paints —
/// measure the note's own text and the break points stop matching the glyphs.
#[derive(Clone, Default)]
pub(super) struct RowPaint {
    /// The visible ranges of the row, in note order. Empty ranges are the hidden
    /// markers.
    pub(super) pieces: Vec<(usize, usize)>,
    /// The quotes drawn as curly ones, as `(note offset, glyph)` in note order.
    pub(super) subs: Vec<(usize, char)>,
    /// The rooms embedded pictures take, as `(note start, note end, columns)`:
    /// bytes the row hides and the space they are replaced with. The wrap model
    /// measures them, which is what stops the text after a picture from being
    /// broken somewhere the picture is standing.
    pub(super) rooms: Vec<(usize, usize, u32)>,
}

impl MarkdownEditor {
    /// Whether the cursor or the selection touches `start..=end` in buffer
    /// offsets. Live preview shows the syntax of anything it touches and hides
    /// the syntax of everything else, and the same rule decides whether a
    /// collapsed row (a fence line, a table's delimiter) comes back.
    fn touches(&self, selection: Option<(usize, usize)>, start: usize, end: usize) -> bool {
        let cursor = self.note.buffer.borrow().cursor();
        (cursor >= start && cursor <= end)
            || selection
                .map(|(a, h)| a.max(h) >= start && a.min(h) <= end)
                .unwrap_or(false)
    }
    /// Which buffer rows the cursor or the selection touches. Live preview draws
    /// those exactly as the file holds them — markers, fence lines, image
    /// sources — and every other row as its reader sees it.
    pub(super) fn active_rows(&self, selection: Option<(usize, usize)>) -> Vec<bool> {
        (0..self.note.buffer.borrow().line_count())
            .map(|row| {
                self.touches(
                    selection,
                    self.note.buffer.borrow().line_start(row),
                    self.note.buffer.borrow().line_end(row),
                )
            })
            .collect()
    }

    /// Whether each buffer row is painted without its markers. Raw mode keeps them
    /// everywhere; preview hides them everywhere, including the cursor's own row,
    /// which is the whole difference between it and live preview; live preview hides
    /// them on every row but the ones the user is working on. `hidden_markers` and
    /// the roll badge both ask, so the rule is stated once.
    pub(super) fn markers_hidden_on(&self, selection: Option<(usize, usize)>) -> Vec<bool> {
        let line_count = self.note.buffer.borrow().line_count();
        match self.view {
            View::Raw => vec![false; line_count],
            View::Preview => vec![true; line_count],
            View::Live => self.active_rows(selection).iter().map(|on| !*on).collect(),
        }
    }

    /// The markdown markers hidden on each buffer row, as merged buffer ranges:
    /// empty on the cursor's row, on a selected row, and on a row with no
    /// markers. Obsidian's live preview rule, and what lets the user see and edit
    /// the syntax of the line they are working on.
    pub(super) fn hidden_markers(
        &self,
        selection: Option<(usize, usize)>,
    ) -> Vec<Vec<(usize, usize)>> {
        let line_count = self.note.buffer.borrow().line_count();
        let Some((_, spans)) = self.style_cache.as_ref() else {
            return vec![Vec::new(); line_count];
        };
        // Which rows keep their markers on — the rule lives in
        // [`Self::markers_hidden_on`], which the roll badge asks too.
        let hidden = self.markers_hidden_on(selection);
        let mut out = Vec::with_capacity(line_count);
        // Spans and rows are both in offset order, so one forward walk finds the
        // spans that touch each row.
        let mut first = 0usize;
        for (row, hides_markers) in hidden.iter().enumerate() {
            let row_start = self.note.buffer.borrow().line_start(row);
            let row_end = self.note.buffer.borrow().line_end(row);
            if !hides_markers {
                out.push(Vec::new());
                continue;
            }
            while first < spans.len() && spans[first].end <= row_start {
                first += 1;
            }
            let touching: Vec<StyleSpan> = spans[first..]
                .iter()
                .take_while(|s| s.start < row_end)
                .copied()
                .collect();
            out.push(mdlayout::hidden_ranges(
                self.note.buffer.borrow().text(),
                &touching,
                row_start,
                row_end,
            ));
        }
        out
    }

    /// The visible pieces of every buffer row: the row minus its hidden markers.
    /// A row with nothing hidden is one piece, painted as the buffer holds it.
    pub(super) fn row_pieces(&self, hidden: &[Vec<(usize, usize)>]) -> Vec<Vec<(usize, usize)>> {
        (0..self.note.buffer.borrow().line_count())
            .map(|row| {
                mdlayout::visible_pieces(
                    self.note.buffer.borrow().line_start(row),
                    self.note.buffer.borrow().line_end(row),
                    hidden.get(row).map(|h| h.as_slice()).unwrap_or(&[]),
                )
            })
            .collect()
    }
    /// Per-buffer-row presentation facts the wrap model needs, gathered from the
    /// style spans in one pass (spans and rows are both in offset order, so a
    /// single forward walk is enough).
    pub(super) fn row_styles(&self) -> Vec<RowStyle> {
        let line_count = self.note.buffer.borrow().line_count();
        let mut rows = vec![RowStyle::default(); line_count];
        // Raw mode paints every row as ordinary text: no heading sizes, no
        // code-block background, no rule across a thematic break, no callout box.
        // The spans are still computed — folding, and whether a row is inside a
        // fenced block, are answers about the *text* — they just do not reach the
        // frame.
        if self.view == View::Raw {
            return rows;
        }
        let Some((_, spans)) = self.style_cache.as_ref() else {
            return rows;
        };
        let mut row = 0usize;
        for span in spans {
            while row < line_count && self.note.buffer.borrow().line_end(row) <= span.start {
                row += 1;
            }
            let style = theme::RunStyle::for_style(span.style, &self.palette);
            let wide = style.is_wide();
            let heading = match span.style {
                Style::Heading { level } => level,
                Style::HeadingMarker => 1,
                _ => 0,
            };
            let block = matches!(span.style, Style::CodeBlock | Style::CodeFence);
            let rule = span.style == Style::Rule;
            let callout = match span.style {
                Style::Callout { kind } => Some(kind),
                _ => None,
            };
            // The title span is the header line: `[!` and `]` are punctuation and the
            // type name and any custom title are `CalloutTitle`, so a row carrying that
            // span is the one row the callout mark belongs to.
            let callout_head = matches!(span.style, Style::CalloutTitle { .. });
            let band = span.style == Style::FrontmatterBlock;
            let broken = span.style == Style::FrontmatterBroken;
            // The first row this span touches. `row` is shadowed inside the walk
            // below, so the answer is taken before it is.
            let first_row = row;
            let mut r = row;
            while r < line_count && self.note.buffer.borrow().line_start(r) < span.end {
                let row = &mut rows[r];
                row.wide |= wide;
                row.heading = row.heading.max(heading);
                row.block |= block;
                row.rule |= rule;
                if callout.is_some() {
                    row.callout = callout;
                }
                row.callout_head |= callout_head;
                if band {
                    row.frontmatter |= FM_BAND;
                    if r == first_row {
                        row.frontmatter |= FM_TOP;
                    }
                    // The last row the span touches, decided by peeking: the walk
                    // does not know it is the last one until it looks past itself.
                    if !(r + 1 < line_count
                        && self.note.buffer.borrow().line_start(r + 1) < span.end)
                    {
                        row.frontmatter |= FM_BOTTOM;
                    }
                }
                if broken {
                    row.frontmatter |= FM_BROKEN;
                }
                r += 1;
            }
        }
        rows
    }
    /// The rows live preview does not draw at all, so they take up no vertical
    /// space: the ``` lines of a fenced block the cursor is not inside, and a
    /// table's `---` delimiter row, which is painted as a rule and has no cell
    /// to edit.
    ///
    /// The delimiter row comes back as its own line as soon as the cursor is on
    /// it (the user is editing `:---:` alignment) or on the header above it,
    /// which is where a cursor in the table usually is; that is also what lets a
    /// freshly typed delimiter row be seen. A fence line comes back when the
    /// cursor is anywhere in its block.
    pub(super) fn collapsed_rows(
        &self,
        selection: Option<(usize, usize)>,
        tables: &[Table],
    ) -> Vec<bool> {
        let line_count = self.note.buffer.borrow().line_count();
        let mut out = vec![false; line_count];
        for table in tables {
            let row = match table.rows.get(table.delimiter) {
                Some(row) => row,
                None => continue,
            };
            let header = table
                .delimiter
                .checked_sub(1)
                .and_then(|index| table.rows.get(index));
            let touched = self.touches(selection, row.start, row.end)
                || header.is_some_and(|head| self.touches(selection, head.start, head.end));
            if touched || row.row >= line_count {
                continue;
            }
            out[row.row] = true;
        }

        let Some((_, spans)) = self.style_cache.as_ref() else {
            return out;
        };
        // Raw mode shows the ``` lines like any other text: the only thing hidden
        // there is nothing.
        if self.view == View::Raw {
            return out;
        }
        // The scanner emits a `CodeFence` span for the opening and the closing
        // line of every block, in order, so they pair up as they are walked. An
        // unterminated block runs to the end of the note.
        let mut row = 0usize;
        let mut open: Option<usize> = None;
        for span in spans {
            while row < line_count && self.note.buffer.borrow().line_end(row) <= span.start {
                row += 1;
            }
            if row >= line_count {
                // A span that starts past the last row is not a span of this text:
                // the cache is answering for a note that is not the one on screen.
                // Spans are in offset order, so nothing after it is either, and
                // there is nothing past the end of the note to hide — what there
                // used to be was an index one row too far.
                break;
            }
            if span.style != Style::CodeFence {
                continue;
            }
            match open.take() {
                None => open = Some(row),
                Some(first) => {
                    if !self.touches(
                        selection,
                        self.note.buffer.borrow().line_start(first),
                        self.note.buffer.borrow().line_end(row),
                    ) {
                        out[first] = true;
                        out[row] = true;
                    }
                }
            }
        }
        if let Some(first) = open.filter(|_| line_count > 0) {
            let last = line_count - 1;
            if !self.touches(
                selection,
                self.note.buffer.borrow().line_start(first),
                self.note.buffer.borrow().line_end(last),
            ) {
                out[first] = true;
            }
        }
        out
    }

    /// Build this frame's display lines: buffer rows split at the wrap points
    /// gpui computes for the current width. The exact same boundaries are handed
    /// to the buffer, so vim's `j`/`k` step over wrapped rows like neovim's and
    /// the buffer's display-line index space is identical to the painted one (if
    /// they ever disagreed the cursor would be drawn on the wrong row).
    ///
    /// A row is measured with the face and size it will be painted with —
    /// `wrappers` holds one line wrapper per (heading level, wide or not), which
    /// is what keeps break points matching the paint — and against the text live
    /// preview actually leaves visible (`paint[row].pieces`, with `paint[row].subs`
    /// drawn over the characters they name), so hidden markers do not take up
    /// room. Boundaries are cached until the painted text, the row's wrapper,
    /// or the width changes.
    pub(super) fn display_lines(
        &mut self,
        width: Pixels,
        wrappers: &mut [LineWrapperHandle],
        rows: &[RowStyle],
        no_wrap: &[bool],
        paint: &[RowPaint],
        collapsed: &[bool],
    ) -> Vec<DisplayLine> {
        let line_count = self.note.buffer.borrow().line_count();
        let cached = self
            .wrap_cache
            .as_ref()
            .filter(|(w, _)| *w == width)
            .map(|(_, rows)| rows);

        let mut segments: Vec<Vec<usize>> = Vec::with_capacity(line_count);
        let mut measured: Vec<CachedRow> = Vec::with_capacity(line_count);
        for row in 0..line_count {
            let row_start = self.note.buffer.borrow().line_start(row);
            let row_end = self.note.buffer.borrow().line_end(row);
            let mut starts = vec![row_start];
            let row_paint = paint.get(row).cloned().unwrap_or_default();
            // A collapsed row is not drawn, so it contributes no display line and
            // the buffer's index space steps over it. It is never reused: whether
            // a row is collapsed follows the cursor, which the cache key does not
            // include.
            if collapsed.get(row).copied().unwrap_or(false) {
                segments.push(Vec::new());
                measured.push(CachedRow {
                    collapsed: true,
                    no_wrap: false,
                    widx: 0,
                    visible: "".into(),
                    starts: Vec::new(),
                });
                continue;
            }
            // A table row is painted as one grid row, and a row drawn as an
            // embedded image is one picture, so neither soft-wraps: the buffer's
            // display model must agree or j/k and the paint fall out of step.
            if no_wrap.get(row).copied().unwrap_or(false) {
                segments.push(starts);
                measured.push(CachedRow {
                    collapsed: false,
                    no_wrap: true,
                    widx: 0,
                    visible: "".into(),
                    starts: vec![0],
                });
                continue;
            }
            // The break points are a pure function of the painted text, the
            // wrapper (face and size), and the width — so those, not the
            // buffer's change id, are what the cache is keyed on. Style moves
            // under unchanged bytes all the time: an eaten `**` cascades bold
            // across the rest of the note, and the painted text — not the raw
            // bytes — is what changed.
            let row_style = rows.get(row).copied().unwrap_or_default();
            let widx = wrapper_index(row_style);
            let map = PieceMap::with_rooms(&row_paint.pieces, &row_paint.subs, &row_paint.rooms);
            let visible = map.painted_text(self.note.buffer.borrow().text());
            let cached_row = cached.as_ref().and_then(|rows| rows.get(row));
            let reused = cached_row.is_some_and(|cached| {
                !cached.collapsed
                    && !cached.no_wrap
                    && cached.widx == widx
                    && cached.visible.as_ref() == &*visible
            });
            if reused {
                // Re-validate even a cached boundary against the current row, so
                // a cache key that ever fails to notice an edit cannot push a
                // segment past the end of the row.
                for rel in &cached_row.expect("checked above").starts {
                    let s = row_start + rel;
                    if s > row_start && s < row_end && s > *starts.last().unwrap() {
                        starts.push(s);
                    }
                }
            } else if width > px(0.) {
                // The wrapper sees the painted text, and its break points are
                // mapped back onto buffer offsets through the same map.
                let wrapper = &mut wrappers[widx];
                for boundary in wrapper.wrap_line(
                    &[LineFragment::text(&visible)],
                    width,
                    IndentAdjustment::NoIndent,
                ) {
                    let s = map.offset_for_index(boundary.ix);
                    if s > row_start && s < row_end && s > *starts.last().unwrap() {
                        starts.push(s);
                    }
                }
            }
            // width == 0 means no measured width yet (the first frame): one
            // display line per row.
            measured.push(CachedRow {
                collapsed: false,
                no_wrap: false,
                widx,
                visible: visible.into(),
                starts: starts.iter().map(|s| s - row_start).collect(),
            });
            segments.push(starts);
        }
        self.wrap_cache = Some((width, measured));

        self.host_slot().set_segments(segments.clone());
        let mut out = Vec::new();
        for (row, starts) in segments.iter().enumerate() {
            let row_end = self.note.buffer.borrow().line_end(row);
            let size = theme::font_size(
                rows.get(row).copied().unwrap_or_default().heading,
                self.font_size,
            );
            for (i, &start) in starts.iter().enumerate() {
                let end = starts.get(i + 1).copied().unwrap_or(row_end);
                out.push(DisplayLine {
                    row,
                    start,
                    end,
                    size,
                });
            }
        }
        out
    }
}
