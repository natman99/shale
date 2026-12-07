//! The element that paints one display line: shaped text with markdown
//! styling, the selection and cursor quads, and the record the editor keeps for
//! hit-testing.
//!
//! A "display line" is a segment of a buffer row: soft wrap splits a long row
//! into several of these, and each one is painted and measured separately.
//!
//! Live preview hides the markdown syntax of a row the cursor is not on, so the
//! painted string is generally *not* one contiguous range of the buffer: the
//! [`PieceMap`] it is painted from is what keeps clicks, the cursor quad and the
//! IME anchored to the right bytes.
//!
//! A row that belongs to a markdown table is the exception: it is never wrapped
//! and its source pipes are not painted. Instead each cell's content is drawn at
//! its column's offset (see [`crate::table_view`]) with grid lines between the
//! columns, so the user sees a table. A table's `---` delimiter row is collapsed
//! out of the display model unless the cursor is on it or on the header, and
//! when it is drawn its cells (the alignment markers) are painted like any
//! other's. Because the painted text is no longer one contiguous string, a
//! painted line is recorded as a list of [`HitSegment`]s — one for an ordinary
//! row, one per cell for a table row — and every x <-> offset question is
//! answered against them.
//!
//! The run builder — the part that turns markdown spans, wiki-links, checker's
//! notes and search matches into the styled [`gpui::TextRun`]s a line is painted
//! from — lives in [`runs`].

pub(crate) mod marks;
pub(crate) mod phantom;
mod runs;
#[cfg(test)]
mod tests;

use runs::{CellShaped, LineStyles, build_runs, cell_styles};

use std::rc::Rc;

use gpui::{
    App, BorderStyle, Bounds, Corners, Edges, Element, ElementId, ElementInputHandler, Entity,
    GlobalElementId, InspectorElementId, IntoElement, LayoutId, Pixels, ShapedLine, SharedString,
    Style as ElementStyle, Window, fill, font, point, px, quad, relative, rgb, transparent_black,
};
use shale_core::mdstyle::{CalloutKind, Style};
use shale_core::theme::Palette;

use crate::dim::fade;
use crate::editor::MarkdownEditor;
use crate::image::ImagePaint;
use crate::preview::PieceMap;
use crate::table_view::TablePaint;
use crate::theme::{self, RunStyle};

/// One painted row: a segment of a buffer row when the row soft-wraps.
#[derive(Clone, Copy)]
pub(crate) struct DisplayLine {
    /// Buffer row this segment comes from.
    pub(crate) row: usize,
    /// First buffer byte of the segment.
    pub(crate) start: usize,
    /// End of the segment, exclusive.
    pub(crate) end: usize,
    /// Text size this segment is shaped and wrapped at (headings are larger).
    pub(crate) size: f32,
}

/// One painted piece of a display line: the whole row for ordinary text, or one
/// cell of a table row.
#[derive(Clone)]
pub(crate) struct HitSegment {
    /// Where the segment was painted, measured from the line's left edge.
    pub(crate) x: Pixels,
    /// The shaped text, which answers x <-> byte-index questions.
    pub(crate) line: ShapedLine,
    /// Which bytes of the note this segment's text came from: one piece for a
    /// table cell, and more than one when live preview hid markers in the middle
    /// of a row.
    pub(crate) map: PieceMap,
}

/// The row sits inside a properties block: paint the band across it.
pub(crate) const FM_BAND: u8 = 1;
/// The block's first row: the boundary hairline goes on its top edge.
pub(crate) const FM_TOP: u8 = 2;
/// The block's last row: the boundary hairline goes on its bottom edge.
pub(crate) const FM_BOTTOM: u8 = 4;
/// The block the parser refused, or a `---` that never closes: the boundary takes
/// the error colour, because the note has no properties and the block is the fact
/// the reader has to be told about.
pub(crate) const FM_BROKEN: u8 = 8;

/// A display line captured during paint, for hit-testing and IME placement.
#[derive(Clone)]
pub(crate) struct HitLine {
    /// Flat display-line index.
    pub(crate) index: usize,
    /// The `!p` readout this row painted, if it painted one. Not a hit target — the chip
    /// asks for nothing back — but it is part of what the row showed, and the only honest
    /// way to test a chip is to measure the paint that made it. This is the text that was
    /// **actually painted**, which is not always the full readout: a long line gets the
    /// short form. The attribute is because the only reader outside this module is
    /// `#[cfg(test)]`.
    #[allow(dead_code)]
    pub(crate) chip: Option<String>,
    /// The row's readout had no room in either length, so the gutter's die mark is saying
    /// that instead. Also what a hover card is asked for.
    #[allow(dead_code)]
    pub(crate) chip_gutter: bool,
    /// Whether this row painted a roll cue's die pill. Not a hit target — the pill asks
    /// for nothing back — but it is part of what the row showed, and the only honest way
    /// to test it is to read the paint that made it.
    #[allow(dead_code)]
    pub(crate) roll_badge: bool,
    /// The session-linked readout this row painted (roadmap P7.10), with the band it
    /// painted it in — relative to the line's left edge, the same space the fold
    /// marker's ranges use — and the chip it painted. This one **is** a hit target:
    /// a click inside the band acts on the chip, and the tests read the same record
    /// because a chip that is computed but never reaches the screen is a bug.
    pub(crate) gm: Option<GmPainted>,
    /// First buffer byte of the segment.
    pub(crate) start: usize,
    /// End of the segment, exclusive.
    pub(crate) end: usize,
    /// The painted pieces, left to right: one for an ordinary row, one per cell
    /// for a table row.
    pub(crate) segments: Vec<HitSegment>,
    /// How wide the painted line is. Not read yet: it is what horizontal
    /// scrolling (for a table wider than the window) will need, and it is what
    /// the wrap-accuracy diagnostics compare against.
    #[allow(dead_code)]
    pub(crate) width: Pixels,
    /// Where it was painted.
    pub(crate) bounds: Bounds<Pixels>,
    /// Whether the line was painted as a thematic break's rule. Not read by the
    /// editor itself — the rule is a quad, not text — but it is what the preview
    /// tests check, and what horizontal scrolling will need alongside `width`.
    #[allow(dead_code)]
    pub(crate) rule: bool,
    /// Whether the line was painted inside a callout's box. Not read by the
    /// editor (the box is a quad, not text), but it is what the preview tests
    /// check.
    #[allow(dead_code)]
    pub(crate) callout: bool,
    /// Whether the line drew its callout's kind mark. Only the header row's first
    /// display line does, which is exactly what the preview tests need to be able to
    /// check: one mark per box, not one per row.
    #[allow(dead_code)]
    pub(crate) callout_mark: bool,
    /// Whether this row's gutter painted the unsaved-work dot. Recorded from what was
    /// painted rather than from what the caller asked for, so a mark that reaches the
    /// element and not the screen is a test failure and not an invisible regression —
    /// which matters now that the gutter's tenants share one list and one painter.
    #[allow(dead_code)]
    pub(crate) gutter_dot: bool,
    /// The row carries a bar the *caller* asked for: today that is the initiative
    /// tracker's accent bar down the marked row's edge (roadmap P7.1). Recorded from the
    /// marks that were actually placed, so a test can tell a painted bar from one that
    /// was only computed. The review overlay's bar comes from `diff` rather than the
    /// caller's list, so this field does not blur the two. Read only by the test hook,
    /// hence the `cfg`.
    #[cfg(test)]
    pub(crate) turn_bar: bool,
    /// Whether this row drew a checker's squiggle. Recorded for the same reason as the
    /// two above: the marks a row was *handed* and the squiggles it *drew* are different
    /// claims once two buffers' marks can reach one screen.
    #[allow(dead_code)]
    pub(crate) marked: bool,
    /// Whether this line drew the caret. Recorded from the element that painted, because
    /// "the caret is on this row" is a claim about the screen: a row can be the caret's
    /// row in the model and still show nothing, which is exactly how an empty row inside
    /// an embedded block lost its caret (the row owned no byte, so the caret test that
    /// compares buffer offsets never matched it).
    #[allow(dead_code)]
    pub(crate) caret: bool,
    /// How much of the line's colour survived the dimming system: 1.0 is the
    /// palette's own. Recorded so the focus-mode tests can see what the frame
    /// actually drew rather than what the model was asked for.
    #[allow(dead_code)]
    pub(crate) dim: f32,
    /// The fold marker this line painted, if any. A folded heading is marked in two
    /// places — a disclosure glyph in the gutter and the hidden count after the row's
    /// text — and a click on either toggles the fold instead of moving the cursor.
    pub(crate) fold_marker: Option<FoldMarker>,
}

/// A folded heading's click target. It is not buffer text, so it lives outside the
/// [`PieceMap`]: it only needs positions and widths.
#[derive(Clone)]
pub(crate) struct FoldMarker {
    /// The x ranges that toggle the fold, each `(first x, last x)` measured from the
    /// line's left edge.
    ///
    /// There are two today: the gutter's disclosure glyph, whose range is **negative**
    /// because the gutter sits left of the line's content edge, and the count that
    /// follows the row's text. A `Vec` rather than two named fields because the gutter
    /// is a shared column that later features will hang more in, and "one click range
    /// per thing drawn" is the shape that grows.
    pub(crate) ranges: Vec<(Pixels, Pixels)>,
    /// The count's shaped text, kept so the paint tests can see what the fold says. The
    /// inline range's right edge is measured from this same shaped line while painting.
    /// The attribute is because the only reader outside this module is `#[cfg(test)]`.
    #[allow(dead_code)]
    pub(crate) line: ShapedLine,
}

impl HitLine {
    /// The segment that owns a buffer offset: the one whose text covers it, or
    /// else the last one to its left. A table's padding and pipes, and a hidden
    /// markdown marker, sit between pieces, so they resolve to the piece on
    /// their left.
    fn segment_index_for(&self, offset: usize) -> usize {
        self.segments
            .iter()
            .position(|s| s.map.covers(offset))
            // Nothing covers it (a click past the end of the line): the last
            // segment that starts before it, or the first one if the line is
            // empty.
            .or_else(|| {
                self.segments
                    .iter()
                    .rposition(|s| s.map.first_offset().is_some_and(|start| start <= offset))
            })
            .unwrap_or(0)
    }

    /// The x of a buffer offset, measured from this line's left edge. The offset
    /// is clamped into the line, because a caller (IME bounds, for one) may ask
    /// for a position just past its end.
    pub(crate) fn x_for_offset(&self, offset: usize) -> Pixels {
        let offset = offset.clamp(self.start, self.end);
        let segment = &self.segments[self.segment_index_for(offset)];
        let column = segment.map.index_for_offset(offset);
        segment.x + segment.line.x_for_index(column)
    }

    /// The buffer offset closest to an x measured from this line's left edge.
    pub(crate) fn offset_for_x(&self, x: Pixels) -> usize {
        let index = self.segments.iter().rposition(|s| s.x <= x).unwrap_or(0);
        let segment = &self.segments[index];
        let column = segment.line.closest_index_for_x(x - segment.x);
        segment
            .map
            .offset_for_index(column)
            .clamp(self.start, self.end)
    }
}

/// One line: text, optional selection and cursor quads.
pub(crate) struct LineElement {
    pub(crate) editor: Entity<MarkdownEditor>,
    /// True for a row painted from *another* note's buffer — the body of an entered
    /// embed (roadmap P4.0b). Its `row`/`index`/`start`/`end` are that note's, so its
    /// hit record must not join the host's `hit_lines`: the host's click scan reads
    /// `start..end` as offsets into its own buffer, and a foreign range would answer
    /// a click with a byte from the wrong note.
    pub(crate) embed: bool,
    pub(crate) row: usize,
    /// Flat display-line index of this row's segment.
    pub(crate) index: usize,
    /// Buffer byte offsets this segment covers (`end` is exclusive).
    pub(crate) start: usize,
    pub(crate) end: usize,
    /// The text actually painted: `start..end` with any hidden markers left out.
    pub(crate) text: SharedString,
    /// Which bytes of the note `text` came from, so an x can be turned back into
    /// a buffer offset. Identity for a table row, whose `text` is the raw row:
    /// the grid paint hides the markers itself, cell by cell, from `hidden`.
    pub(crate) map: PieceMap,
    /// The markdown markers hidden on this row, as buffer ranges. Empty for an
    /// ordinary row, where they are already left out of `text`; a table row needs
    /// them because the grid paint builds each cell's text on its own.
    pub(crate) hidden: Vec<(usize, usize)>,
    /// The straight quotes drawn curly on this line, as `(buffer offset, glyph)` in
    /// note order. Already applied to `text` and `map` for an ordinary line; a
    /// table row needs them because each cell's text is built on its own.
    pub(crate) quotes: Vec<(usize, char)>,
    /// Selection within the painted text, as painted-string byte indices.
    pub(crate) line_sel: Option<(usize, usize)>,
    /// The cursor, as a painted-string byte index.
    pub(crate) cursor_col: Option<usize>,
    /// True when this line's pane does not have the keyboard: the cursor block
    /// still paints, but faded, so the eye jumps to the live pane's solid one
    /// without the other panes' carets disappearing on switch.
    pub(crate) cursor_dim: bool,
    pub(crate) insert: bool,
    /// (start, end, resolved) **buffer** byte spans of wiki-links overlapping
    /// this display line.
    pub(crate) links: Vec<(usize, usize, bool)>,
    /// (start, end, style) **buffer** byte markdown spans overlapping this
    /// display line, in the order the scanner emitted them (block spans first,
    /// so later spans win). Re-based onto the painted text before shaping.
    pub(crate) spans: Vec<(usize, usize, Style)>,
    /// (start, end) **buffer** byte ranges the spell and grammar checker has
    /// something to say about, drawn as wavy underlines. Re-based onto the
    /// painted text the same way the spans are.
    pub(crate) marks: Vec<(usize, usize)>,
    /// (start, end) **buffer** byte ranges the `/` search matched, drawn with a
    /// background under the text. Re-based like the marks.
    pub(crate) hits: Vec<(usize, usize)>,
    /// The one `/` match the cursor is on, as a **buffer** byte range: drawn over
    /// the others so the current match in a run of `n`/`N` stands out. `None`
    /// when there is no current match.
    pub(crate) active: Option<(usize, usize)>,
    /// Text size to shape and paint at; the line's height follows it.
    pub(crate) size: f32,
    /// How much of this line's colour survives: 1.0 is the palette's own, less is
    /// every colour it draws pulled toward the background by the dimming system.
    /// The cursor, the selection and a search match's background are never faded,
    /// because those are the user's marks on the text rather than the text.
    pub(crate) dim: f32,
    /// Whether the row belongs to a fenced code block, whose background spans
    /// the full width of the editor rather than just its text.
    pub(crate) block: bool,
    /// Which of the [`FM_*`] bits apply to this row: the line element paints a
    /// background band across a properties block's rows and a hairline at its outer
    /// edges, the way [`Self::block`]'s background says "these lines are one thing".
    /// Nothing inside the block is hidden — it is the note's data, and it shows what
    /// the file says — so the band is what makes it read as a block at a glance.
    pub(crate) frontmatter: u8,
    /// Whether the row is a thematic break whose dashes live preview hid: the
    /// element draws a rule across its width in their place.
    pub(crate) rule: bool,
    /// Set when the row belongs to an Obsidian callout: the element paints a
    /// box behind the line and an accent bar on its left edge, in the colour
    /// that matches the callout's type.
    pub(crate) callout: Option<CalloutKind>,
    /// Draw the callout's kind mark on this display line.
    ///
    /// True for the first display line of a callout's **header** row (the `> [!type]`
    /// line). Not simply "the header row": a wrapped header is several display lines at
    /// the same left edge, and a mark on each would be a stripe of the same glyph down
    /// the gutter. The mark belongs to the box, so it is drawn once.
    pub(crate) callout_mark: bool,
    /// Set when this row is a table row: the grid to paint instead of the raw
    /// markdown, whose pipes are then left out because they are not cell
    /// content.
    pub(crate) table: Option<TablePaint>,
    /// Set when this row is drawn as an embedded image instead of as text: the
    /// picture and the rectangle it fits in, which is also the line's height.
    pub(crate) image: Option<ImagePaint>,
    /// Pictures sitting inside this line's text, each with the buffer byte its
    /// source starts at: the form a picture imported from another editor arrives
    /// in. The line's text holds a room of blank where each source is hidden, and
    /// the picture is drawn over it.
    pub(crate) inline_images: Vec<(usize, ImagePaint)>,
    /// The width of one character cell, which turns the grid's character
    /// geometry into pixels.
    pub(crate) char_width: Pixels,
    /// The palette this line is painted with, shared from the editor. Every
    /// colour in the element (text runs, the cursor and selection quads, the
    /// table grid, a callout's box) comes from it, so a theme change is one
    /// assignment on the editor rather than a change here.
    pub(crate) palette: Rc<Palette>,
    /// Set when this row opens a closed fold: what its marker says. A heading's
    /// marker counts the rows it hides; a query note's marker names what the file
    /// computed, because the rows it hides are a program and the reader did not
    /// come to count them. The element draws the words after the row's text and a
    /// disclosure glyph in the gutter, and records both x ranges, so a click on
    /// either opens the fold again.
    pub(crate) fold: Option<shale_core::fold::FoldMark>,
    /// Set when a queued agent proposal would take this row away (roadmap P2.5b). The row
    /// is the note's own text — a removal has nothing phantom about it — so what changes
    /// is how it is painted: struck through, in the palette's red, with a bar down its
    /// left edge that continues into the phantom lines below.
    pub(crate) diff: Option<DiffRow>,
    /// Marks the caller hangs in this row's gutter, beyond the ones the row's own state
    /// already implies (see [`Self::gutter_marks`]).
    ///
    /// This is the door every future gutter feature walks through — an unsaved-work dot,
    /// a line number, a bookmark — instead of a new field, a new colour argument and a
    /// new paint call each time.
    pub(crate) gutter: Vec<marks::GutterMark>,
    /// The readout a `!p` line asks for, in both lengths the row might afford
    /// ([`Chip`]). Painted **after** the line's
    /// text and never spliced into it: the buffer holds only what the user typed, and the
    /// piece map, the cursor and the selection are all measured against buffer text, so a
    /// synthetic character inside the run list would move the caret off its character. It
    /// is shaped on its own for the same reason a fold marker is.
    pub(crate) chip: Option<Chip>,
    /// The buffer byte a roll cue's hidden `!r` marker starts at, when live preview
    /// hid it: the line's text holds a room of blank where the marker was, and the
    /// die pill is painted over it — the picture mechanism, at a fixed width
    /// ([`crate::style::ROLL_BADGE_COLUMNS`]). A click on the pill lands on the
    /// marker's first byte, which brings the source back for editing.
    pub(crate) roll_badge: Option<usize>,
    /// A session-linked readout (roadmap P7.10): the cue's section hint or the
    /// counter's bar, painted after the row's text like the dice chip. Unlike the
    /// dice chip this one answers a click, so the paint records what it drew and
    /// where — the `HitLine`/`PhantomHit` discipline: the click acts on the
    /// payload the paint carried, never on a search of the text.
    pub(crate) gm: Option<GmChip>,
}

/// A session-linked chip (roadmap P7.10), as the core scan found it. The payload
/// is what a click acts on: the counter's byte range gets spliced, the cue's
/// title gets copied. It is only honest against the text that was scanned — the
/// click re-checks it against the buffer before acting (chips-plan EDGE-C1).
#[derive(Debug, Clone)]
pub(crate) enum GmChip {
    /// `> [!cue]`: the section hint beside the header row.
    Cue(shale_core::chips::CueChip),
    /// `> [!counter]`: the bar after the `n / m` row.
    Counter(shale_core::chips::CounterChip),
}

/// What a row's session-linked readout turned out to be once measured: the cue's
/// shaped words, or the counter's bar geometry in cells.
enum PreparedGm {
    /// The section hint, shaped (`→ The Fall`, or just `→` when only that fits).
    /// Boxed: a shaped line is far bigger than bar geometry, and the prepaint
    /// enum sits on the stack of every row's paint pass.
    Cue(Box<ShapedLine>),
    /// The bar: `cells` cells wide, `filled` of them filled. A bar wider than the
    /// row's room is no bar at all — the gutter's clock mark already says what the
    /// box is, so there is no fallback shape to fall back to.
    Counter { cells: usize, filled: usize },
}

/// Which length a row of `room` pixels can afford for a readout of `full` / `short`
/// width. Stated apart from the paint because it is a rule about numbers, and the harness
/// cannot build a pane narrow enough to reach the last branch — a wrapped line hands the
/// chip back the room its own wrap took away, so only a genuinely narrow split gets there.
#[derive(Debug, PartialEq, Eq)]
enum ChipFit {
    /// The whole readout fits.
    Full,
    /// Only the one figure fits.
    Short,
    /// Neither does: the gutter's die mark is what the row can say.
    Gutter,
}

fn chip_fit(room: Pixels, full: Pixels, short: Pixels) -> ChipFit {
    if full <= room {
        ChipFit::Full
    } else if short <= room {
        ChipFit::Short
    } else {
        ChipFit::Gutter
    }
}

/// What a `!p` line asks to be read out, in the two lengths a row can afford.
///
/// The full readout is the answer; the short one is what survives when the line is long
/// enough that the full one would run past the text column. The short form keeps the one
/// figure that matters — the chance, or the average with the word that says what it is —
/// because a chip that gets clipped says nothing at all. When even the short form cannot
/// fit, the row takes the gutter's die mark instead ([`marks::Mark::Die`]) and the figure
/// comes back on hover.
#[derive(Debug, Clone)]
pub(crate) struct Chip {
    /// The whole readout: `40% hits · avg 13.5 · crit 5%`.
    pub(crate) full: SharedString,
    /// The figure and enough about it to say where it came from: `40%`, or `avg 13`.
    pub(crate) short: SharedString,
}

/// A session-linked readout as it was painted: where the band sits and what the
/// band means. The click and the tests read the same record, so "the bar painted
/// there" and "the click acted there" cannot drift apart.
#[derive(Debug, Clone)]
pub(crate) struct GmPainted {
    /// The painted band, relative to the line's left edge — the coordinate space
    /// [`HitLine::fold_marker`] ranges use, which is what a click's `local_x`
    /// is measured in.
    pub(crate) band: (Pixels, Pixels),
    /// The chip that was painted, payload included.
    pub(crate) chip: GmChip,
}

/// What a phantom row's session-linked chip does when clicked (roadmap P7.10
/// M4, EDGE-C11). A phantom row is a picture of **another** note's row, so the
/// payload cannot carry byte ranges into this buffer: it names the note the row
/// was cut from, the row of it the bar stood on, and the value's digits as a
/// column range within that row. The click resolves the note through the
/// window's registry and re-checks the digits there before splicing — the same
/// freshness rule as the host's chips (EDGE-C1).
#[derive(Debug, Clone)]
pub(crate) enum GmAction {
    /// Copy the cue's payload (ruling G′): the body when it says anything — a
    /// parked song link — and the title otherwise. `label` names the chip for
    /// the receipt; `copy` is what lands on the clipboard.
    Copy { label: String, copy: String },
    /// Tick the counter in the note that owns the row.
    Tick {
        /// The note the row was cut from.
        path: std::path::PathBuf,
        /// The row of that note the bar stood on.
        row: usize,
        /// The value's digits, as a column range within that row.
        digits: (usize, usize),
        /// The value and maximum as painted: the target buffer must still read
        /// the same numbers at those columns, or the click refuses.
        value: i64,
        max: i64,
        /// The counter's name, for the receipt.
        title: Option<String>,
    },
}

/// A phantom row's session-linked readout as it was painted: the band, relative
/// to the row's `bounds` left edge, and the payload the band answers with. The
/// click and the tests read the same record.
#[derive(Debug, Clone)]
pub(crate) struct GmBand {
    pub(crate) band: (Pixels, Pixels),
    pub(crate) action: GmAction,
}

/// A counter tick as one travelling value: the fields arrive together inside
/// `GmAction::Tick` and go together to the editor that owns the note, so they
/// ride the event and the entry point as one payload rather than five scalars.
/// `down` is not part of the paint — it is which button answered (left winds up
/// to the maximum, right back to zero, 2026-12-07).
#[derive(Debug, Clone)]
pub(crate) struct CounterTick {
    /// The row of the owning note the bar stood on.
    pub(crate) row: usize,
    /// The value's digits, as a column range within that row.
    pub(crate) digits: (usize, usize),
    /// The value and maximum as painted: the target buffer must still read the
    /// same numbers at those columns, or the click refuses (EDGE-C1).
    pub(crate) value: i64,
    pub(crate) max: i64,
    /// The counter's name, for the receipt.
    pub(crate) title: Option<String>,
    /// Which way the click walked it.
    pub(crate) down: bool,
}

/// A phantom row's chip: what to paint and what the click does. Carried together
/// because a chip that paints but cannot answer, or answers but was never
/// painted, is half an affordance.
#[derive(Debug, Clone)]
pub(crate) struct PhantomChip {
    /// The chip as the body scan found it — the picture to paint.
    pub(crate) chip: GmChip,
    /// The click's payload, addressed to the note that owns the row. `None`
    /// means the chip paints but answers nothing — a cue with neither a title
    /// nor a body has a hint and nothing to copy (rulings F/G′), and the click
    /// is left to the row's ordinary answer.
    pub(crate) action: Option<GmAction>,
}

/// A row a queued proposal would take away.
#[derive(Debug, Clone, Copy)]
pub(crate) struct DiffRow {
    /// The row's text and its left bar: the palette's `diff_delete`. A proposed change
    /// is not an error, so this is the palette's own red rather than a louder one
    /// (`design-language.md` §1).
    pub(crate) color: u32,
    /// The hunk the review strip's marker is on, which gets a wider bar so the strip and
    /// the note point at the same change.
    pub(crate) current: bool,
}

/// The text a folded heading carries: the number of rows the fold hides, so the user
/// can see how much is out of view. The affordance that opens it again is a glyph in
/// the gutter rather than a symbol in front of these words, because the gutter is only
/// [`crate::style::GUTTER`] wide and the words do not fit in it.
fn fold_label(hidden: usize) -> String {
    format!(
        " {hidden} more {}",
        if hidden == 1 { "line" } else { "lines" }
    )
}

pub(crate) struct LinePrepaint {
    /// The whole line's shaped text, for an ordinary row.
    line: Option<ShapedLine>,
    /// The `!p` readout chosen for this row: the full one, the short one, or neither when
    /// the row has no room for either.
    chip: Option<ShapedLine>,
    /// The row's readout did not fit in any length, so its gutter mark is saying that.
    chip_gutter: bool,
    /// The session-linked readout chosen for this row (roadmap P7.10), measured
    /// against the row's room like the dice chip, or `None` when the row has none.
    gm: Option<PreparedGm>,
    /// One entry per cell, for a table row.
    cells: Vec<CellShaped>,
    /// The fold marker (` 4 more lines`), shaped separately because it is not part of
    /// the buffer text and so has no offset in the piece map.
    marker: Option<ShapedLine>,
    /// The folded heading's gutter glyph (`▸`), shaped on its own for the same reason.
    fold_glyph: Option<ShapedLine>,
}

impl LineElement {
    /// Everything this row hangs in the gutter: what the row's own state implies, then
    /// what the caller added.
    ///
    /// The order is the precedence — a callout's kind glyph outranks a dot the caller
    /// pushed, because the kind cannot be carried by colour alone (that is `marks`' whole
    /// reason for existing) while unsaved work is still reported by the tab. A new tenant
    /// picks its place in this list rather than getting a field and a paint call of its
    /// own.
    fn gutter_marks(&self) -> Vec<marks::GutterMark> {
        let mut out = Vec::new();
        // A row a proposal would take away carries the hunk's rule down the gutter, so
        // the struck rows and the phantom lines under them read as one block.
        if let Some(diff) = self.diff {
            out.push(marks::GutterMark::Bar {
                width: if diff.current { px(3.) } else { px(2.) },
                color: fade(diff.color, self.palette.bg, self.dim),
            });
        }
        // A callout's type is carried by shape as well as colour, and only the header
        // row's first display line draws it: a wrapped header is several display lines at
        // one left edge, and a mark on each would be a stripe of the same glyph.
        if let (Some(kind), true) = (self.callout, self.callout_mark) {
            out.push(marks::GutterMark::Glyph {
                mark: marks::mark_for(kind),
                color: fade(self.palette.callout_accent(kind), self.palette.bg, self.dim),
            });
        }
        out.extend(self.gutter.iter().copied());
        out
    }

    /// The x of a cell's content, measured from the line's left edge.
    fn cell_x(&self, cell_x: usize) -> Pixels {
        px(cell_x as f32 * f32::from(self.char_width))
    }

    /// How tall this line is: as tall as its picture when it has one, and
    /// otherwise the height its text size implies.
    fn height(&self) -> f32 {
        self.image
            .as_ref()
            .map(|image| f32::from(image.height))
            .unwrap_or_else(|| theme::line_height(self.size))
    }

    /// The font size a shaped gutter mark on this row is drawn at.
    ///
    /// [`crate::style::GUTTER_GLYPH_SIZE`] rather than the row's own size, so a mark in
    /// the column is the same size whatever it sits beside — a heading's `▸` at 22 px is
    /// wider than the column and gets cropped at its edge. Capped by the row's size as
    /// well, so a note set below the body size still has a mark that fits its line.
    fn gutter_glyph_size(&self) -> f32 {
        self.size.min(crate::style::GUTTER_GLYPH_SIZE)
    }

    /// Paints one row of a table: the header's background, the grid lines, the
    /// rule under the header, then each cell's text with its own selection and
    /// cursor quads.
    fn paint_table(
        &self,
        bounds: Bounds<Pixels>,
        prepaint: &LinePrepaint,
        table: &TablePaint,
        window: &mut Window,
        cx: &mut App,
    ) {
        let left = bounds.left();
        let grid_width = px(table.total as f32 * f32::from(self.char_width));

        // The header row is shaded so the table reads as a table even before
        // the rules are drawn.
        if table.header {
            window.paint_quad(fill(
                Bounds::from_corners(
                    gpui::point(left, bounds.top()),
                    gpui::point(left + grid_width, bounds.bottom()),
                ),
                rgb(self.palette.table_header_bg),
            ));
        }
        // A vertical rule on every row, at each column boundary, so the columns
        // line up across the whole table.
        for boundary in &table.boundaries {
            let x = left + self.cell_x(*boundary);
            window.paint_quad(fill(
                Bounds::from_corners(
                    gpui::point(x - px(0.5), bounds.top()),
                    gpui::point(x + px(0.5), bounds.bottom()),
                ),
                rgb(self.palette.table_line),
            ));
        }
        // The rule under the header. It is painted once: along the delimiter
        // row's top edge while live preview draws that row, and along the
        // header's bottom edge when the delimiter row is collapsed away (or has
        // scrolled out of view, which would leave the rule unpainted otherwise).
        let rule_y = if table.delimiter {
            Some(bounds.top())
        } else if table.rule_below {
            Some(bounds.bottom() - px(1.))
        } else {
            None
        };
        if let Some(y) = rule_y {
            window.paint_quad(fill(
                Bounds::from_corners(
                    gpui::point(left, y),
                    gpui::point(left + grid_width, y + px(1.)),
                ),
                rgb(self.palette.table_line),
            ));
        }

        for (cell, shaped) in table.cells.iter().zip(prepaint.cells.iter()) {
            let x = left + self.cell_x(cell.x);
            // The selection is relative to the start of the painted line, and a
            // table row's line is the raw row, so it can be turned back into
            // buffer offsets and mapped into the cell's own painted text.
            if let Some((s, e)) = self.line_sel {
                let (lo, hi) = (s.max(cell.start - self.start), e.min(cell.end - self.start));
                if hi > lo {
                    let x0 = x + shaped
                        .line
                        .x_for_index(shaped.map.index_for_offset(self.start + lo));
                    let x1 = x + shaped
                        .line
                        .x_for_index(shaped.map.index_for_offset(self.start + hi));
                    window.paint_quad(fill(
                        Bounds::from_corners(
                            gpui::point(x0, bounds.top()),
                            gpui::point(x1.max(x0 + px(1.)), bounds.bottom()),
                        ),
                        rgb(self.palette.selection),
                    ));
                }
            }
            if let Err(err) = shaped.line.paint_background(
                gpui::point(x, bounds.top()),
                px(theme::line_height(self.size)),
                gpui::TextAlign::default(),
                None,
                window,
                cx,
            ) {
                tracing::warn!(row = self.row, "failed to paint cell background: {err:#}");
            }
            if let Err(err) = shaped.line.paint(
                gpui::point(x, bounds.top()),
                px(theme::line_height(self.size)),
                gpui::TextAlign::default(),
                None,
                window,
                cx,
            ) {
                tracing::warn!(row = self.row, "failed to paint cell: {err:#}");
            }
        }

        // The cursor sits on a cell, which the grid geometry places exactly.
        if let Some(col) = self.cursor_col {
            let offset = self.start + col;
            if let Some(cell) = table.cell_for(offset) {
                let shaped = table
                    .cells
                    .iter()
                    .position(|c| c.column == cell.column)
                    .and_then(|i| prepaint.cells.get(i))
                    .cloned()
                    .unwrap_or_else(|| CellShaped {
                        line: window.text_system().shape_line(
                            SharedString::from(""),
                            px(self.size),
                            &[],
                            None,
                        ),
                        map: PieceMap::identity(cell.start, cell.end),
                    });
                let index = shaped.map.index_for_offset(self.start + col);
                let x = left + self.cell_x(cell.x) + shaped.line.x_for_index(index);
                let width = if self.insert {
                    px(1.5)
                } else {
                    self.char_width.max(px(7.))
                };
                let mut cursor_color: gpui::Hsla = rgb(self.palette.cursor).into();
                if self.cursor_dim {
                    cursor_color.a = 0.35;
                }
                window.paint_quad(fill(
                    Bounds::from_corners(
                        gpui::point(x, bounds.top()),
                        gpui::point(x + width, bounds.bottom()),
                    ),
                    cursor_color,
                ));
            }
        }
    }
}

impl IntoElement for LineElement {
    type Element = Self;

    fn into_element(self) -> Self::Element {
        self
    }
}

impl Element for LineElement {
    type RequestLayoutState = ();
    type PrepaintState = LinePrepaint;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let mut style = ElementStyle::default();
        style.size.width = relative(1.).into();
        style.size.height = px(self.height()).into();
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        let text_system = window.text_system();
        let base_font = font(self.editor.read(cx).font_family());
        let Some(table) = self.table.clone() else {
            // The spans are buffer offsets and the runs are painted-text offsets,
            // so they are clipped to the painted pieces and re-based first.
            let styles = LineStyles {
                spans: self.map.rebase_spans(&self.spans),
                links: self.map.rebase_links(&self.links),
                marks: self.map.rebase_marks(&self.marks),
                hits: self.map.rebase_marks(&self.hits),
                active: self
                    .active
                    .map(|range| self.map.rebase_marks(&[range]))
                    .unwrap_or_default(),
                diff: self.diff.map(|diff| diff.color),
            };
            let runs = build_runs(&self.text, &styles, &base_font, &self.palette, self.dim);
            #[cfg(test)]
            {
                let mut at = 0usize;
                let painted: Vec<(usize, usize, usize, gpui::Hsla)> = runs
                    .iter()
                    .map(|run| {
                        let record = (self.index, at, at + run.len, run.color);
                        at += run.len;
                        record
                    })
                    .collect();
                self.editor.update(cx, |editor, _cx| {
                    editor.run_colours.extend(painted);
                });
            }
            let line = text_system.shape_line(self.text.clone(), px(self.size), &runs, None);
            // The fold marker is not buffer text, so it is shaped on its own and
            // painted after the line rather than being spliced into it.
            let marker = self.fold.as_ref().map(|mark| {
                let label = mark
                    .title
                    .as_ref()
                    .map(|title| format!(" {title}"))
                    .unwrap_or_else(|| fold_label(mark.hidden));
                let style = RunStyle {
                    color: self.palette.dim,
                    ..RunStyle::plain(&self.palette)
                };
                text_system.shape_line(
                    SharedString::from(label.clone()),
                    px(self.size),
                    &[style.text_run(label.len(), &base_font)],
                    None,
                )
            });
            // The gutter's half of the same affordance: the disclosure glyph the file
            // tree already uses for a closed folder, so a folded heading speaks the
            // app's existing language rather than inventing a second one. It is shaped
            // at the gutter's size, not the row's: a heading's `▸` would be wider than
            // the column and get cropped at its edge.
            let fold_glyph = self.fold.as_ref().map(|_| {
                let glyph = crate::style::GLYPH_COLLAPSED;
                let style = RunStyle {
                    color: self.palette.dim,
                    ..RunStyle::plain(&self.palette)
                };
                text_system.shape_line(
                    SharedString::from(glyph),
                    px(self.gutter_glyph_size()),
                    &[style.text_run(glyph.len(), &base_font)],
                    None,
                )
            });
            // The readout is shaped here, not in the paint pass, because its width is
            // only knowable once it is shaped — and it is the row's own size, so a chip
            // on a heading row is as big as the heading.
            // Both lengths are shaped, because the choice between them is a measurement:
            // the row's own width is the only honest way to know whether the full readout
            // runs off the edge. The chip is the palette's `dice` colour — brighter than
            // the prose on purpose, since it is the app answering a question the note
            // asked, and a reader scanning a page of notes should find it by colour.
            let shaped = self.chip.clone().map(|chip| {
                let style = RunStyle {
                    color: self.palette.dice,
                    ..RunStyle::plain(&self.palette)
                };
                let full = {
                    let run = style.text_run(chip.full.len(), &base_font);
                    text_system.shape_line(chip.full.clone(), px(self.size), &[run], None)
                };
                let short = {
                    let run = style.text_run(chip.short.len(), &base_font);
                    text_system.shape_line(chip.short, px(self.size), &[run], None)
                };
                (full, short)
            });
            // How much room is left after the row's text. A fold marker would claim some
            // of it too, but a `!p` line is a paragraph and a folded heading is not one,
            // so the two never compete for the same row.
            let room = bounds.size.width - (line.width() + self.char_width);
            let (chip, chip_gutter) = match shaped {
                None => (None, false),
                Some((full, short)) => match chip_fit(room, full.width(), short.width()) {
                    ChipFit::Full => (Some(full), false),
                    ChipFit::Short => (Some(short), false),
                    ChipFit::Gutter => (None, true),
                },
            };
            // The session-linked readout (roadmap P7.10), measured against the same
            // room. The cue's hint is words, so it takes the dice chip's full/short
            // rule; the counter's bar is quads, so its rule is one comparison: cells
            // that fit, or no bar. Neither has a gutter fallback because the gutter
            // already carries the box's mark — a flag or a clock — and a second glyph
            // would be the same sentence said twice.
            let gm = self.gm.as_ref().and_then(|gm| match gm {
                GmChip::Cue(cue) => {
                    let anchor = cue.anchor.as_ref()?;
                    let style = RunStyle {
                        color: self.palette.tag,
                        ..RunStyle::plain(&self.palette)
                    };
                    let full: SharedString = format!("→ {anchor}").into();
                    let short: SharedString = "→".into();
                    let full = text_system.shape_line(
                        full.clone(),
                        px(self.size),
                        &[style.text_run(full.len(), &base_font)],
                        None,
                    );
                    let short = text_system.shape_line(
                        short.clone(),
                        px(self.size),
                        &[style.text_run(short.len(), &base_font)],
                        None,
                    );
                    match chip_fit(room, full.width(), short.width()) {
                        ChipFit::Full => Some(PreparedGm::Cue(Box::new(full))),
                        // The arrow alone says "anchored" without naming where; the
                        // gutter flag already says what the row is, so half a hint
                        // still beats no hint.
                        ChipFit::Short => Some(PreparedGm::Cue(Box::new(short))),
                        ChipFit::Gutter => None,
                    }
                }
                GmChip::Counter(counter) => {
                    // Ruling C: `min(m, 12)` cells, filled = round(n/m × cells). A
                    // maximum of zero has no cells to paint (EDGE-C4), and a value
                    // past its maximum paints full (EDGE-C3) — the bar is paint, the
                    // numbers are the truth.
                    let cells = counter.max.clamp(0, 12) as usize;
                    if cells == 0 {
                        return None;
                    }
                    let filled = if counter.max <= 0 {
                        0
                    } else {
                        ((counter.value.max(0) as f64 / counter.max as f64) * cells as f64).round()
                            as usize
                    }
                    .min(cells);
                    let width = self.char_width * cells as f32;
                    (width <= room).then_some(PreparedGm::Counter { cells, filled })
                }
            });
            return LinePrepaint {
                line: Some(line),
                chip,
                chip_gutter,
                gm,
                cells: Vec::new(),
                marker,
                fold_glyph,
            };
        };
        // A table row is shaped cell by cell, each with only the styles that
        // fall inside it, because the cells are painted at column offsets rather
        // than as one string. A cell's text leaves out the row's hidden markers,
        // exactly as an ordinary row's does. The delimiter row is shaped like any
        // other: its cells are the alignment markers, which is what the user
        // edits when the row is drawn.
        let text = self.text.to_string();
        let cells = table
            .cells
            .iter()
            .map(|cell| {
                let pieces =
                    shale_core::mdlayout::visible_pieces(cell.start, cell.end, &self.hidden);
                let map = PieceMap::with_substitutions(&pieces, &self.quotes);
                let painted = map.painted_text_from(&text, self.start);
                let styles = cell_styles(
                    &self.spans,
                    &self.links,
                    &self.marks,
                    &self.hits,
                    self.active,
                    self.diff.map(|diff| diff.color),
                    &map,
                );
                let runs = build_runs(&painted, &styles, &base_font, &self.palette, self.dim);
                CellShaped {
                    line: text_system.shape_line(
                        SharedString::from(painted),
                        px(self.size),
                        &runs,
                        None,
                    ),
                    map,
                }
            })
            .collect();
        LinePrepaint {
            line: None,
            // A table row is painted cell by cell at column offsets; there is no "end of
            // the line" for a chip to sit after, and a `!p` inside a table is a typo
            // about a cell, not a request.
            chip: None,
            chip_gutter: false,
            gm: None,
            cells,
            marker: None,
            fold_glyph: None,
        }
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        // gpui only routes typed characters to an input handler that was
        // registered during the current frame's paint, so exactly one line
        // element per frame registers it (with the bounds of the first painted
        // line, which is also what IME candidate windows anchor to).
        let register = self.editor.update(cx, |editor, _| {
            if editor.input_registered {
                false
            } else {
                editor.input_registered = true;
                true
            }
        });
        if register {
            let focus_handle = self.editor.read(cx).focus_handle.clone();
            window.handle_input(
                &focus_handle,
                ElementInputHandler::new(bounds, self.editor.clone()),
                cx,
            );
        }

        // Everything this row hangs in the gutter — a proposal's rule, a callout's kind
        // glyph, whatever the caller added — through one painter, at one x. The column is
        // measured back from the gutter's edge because `bounds` starts at the text
        // column: a mark painted at `bounds.left()` sits on top of the first glyph, which
        // is the one thing neither a struck line nor a marked heading can afford.
        // A readout that fit neither length leaves its shape here. It is pushed last, so
        // it loses to a callout's kind mark: the gutter paints one glyph per row, and the
        // callout is telling the reader what the row *is* while the die only says a figure
        // did not fit.
        let mut gutter = self.gutter_marks();
        if prepaint.chip_gutter {
            gutter.push(marks::GutterMark::Glyph {
                mark: marks::Mark::Die,
                color: self.palette.dice,
            });
        }
        marks::paint_gutter(
            &gutter,
            bounds.left() - crate::style::GUTTER,
            bounds.top(),
            px(self.height()),
            window,
        );

        // A fenced block's background covers the whole line, not just its text.
        // The block's own colours fade with the rest of the row, or a dimmed code
        // block would still shout at the reader from across the note.
        if self.block {
            window.paint_quad(fill(
                bounds,
                rgb(fade(self.palette.code_block_bg, self.palette.bg, self.dim)),
            ));
        }

        // A callout is a box: a background across the whole line and an accent
        // bar on its left edge in the colour of its type. The `>` markers and
        // the `[!type]` header are hidden by live preview, so what is left of
        // the line reads as the box's content.
        if let Some(kind) = self.callout {
            window.paint_quad(fill(
                bounds,
                rgb(fade(self.palette.callout_bg, self.palette.bg, self.dim)),
            ));
            window.paint_quad(fill(
                Bounds::from_corners(
                    gpui::point(bounds.left(), bounds.top()),
                    gpui::point(bounds.left() + px(2.), bounds.bottom()),
                ),
                rgb(fade(
                    self.palette.callout_accent(kind),
                    self.palette.bg,
                    self.dim,
                )),
            ));
            // The kind's mark, hung in the gutter to the left of the box.
            //
            // Colour alone cannot carry this: the palette gives fourteen kinds ten
            // colours, and `info`/`todo`, `abstract`/`example`, `tip`/`success` and
            // `danger`/`bug` share one outright ([`marks`]). With live preview hiding the
            // `[!type]` header there is nothing else left saying which kind it is, so the
            // shape is the second channel `design-language.md` §8 asks for.
        }

        // A properties block is a region, not a run: a band across every row of it,
        // and a hairline along its outer edges. The band is the same claim a fenced
        // block's background makes — these rows are one thing — and it is drawn from
        // the parser's own range, so it cannot cover rows the index does not read as
        // properties. A block the parser refused keeps the band (those rows *are* the
        // block) and takes the error colour for its boundary, which is what tells the
        // two apart without a second mark anywhere.
        if self.frontmatter & FM_BAND != 0 {
            window.paint_quad(fill(
                bounds,
                rgb(fade(
                    self.palette.frontmatter_block_bg,
                    self.palette.bg,
                    self.dim,
                )),
            ));
            let edge = if self.frontmatter & FM_BROKEN != 0 {
                self.palette.callout_danger
            } else {
                self.palette.frontmatter
            };
            for (bit, at) in [
                (FM_TOP, bounds.top()),
                (FM_BOTTOM, bounds.bottom() - px(1.)),
            ] {
                if self.frontmatter & bit != 0 {
                    window.paint_quad(fill(
                        Bounds::from_corners(
                            gpui::point(bounds.left(), at),
                            gpui::point(bounds.right(), at + px(1.)),
                        ),
                        rgb(fade(edge, self.palette.bg, self.dim)),
                    ));
                }
            }
        }

        // A thematic break is a rule across the editor, not the dashes the file
        // holds: `prepaint` shaped an empty line because live preview hid them,
        // and they come back on the row the cursor is on.
        if self.rule {
            let y = bounds.top() + px(f32::from(bounds.size.height) / 2.);
            window.paint_quad(fill(
                Bounds::from_corners(
                    gpui::point(bounds.left(), y - px(0.5)),
                    gpui::point(bounds.right(), y + px(0.5)),
                ),
                rgb(fade(self.palette.table_line, self.palette.bg, self.dim)),
            ));
        }

        // An embedded image fills the line's height, and its source text is not
        // painted while the picture is: clicking the picture puts the cursor on
        // the row, which is what brings the source back.
        if let Some(image) = self.image.clone() {
            let image_bounds = Bounds::from_corners(
                bounds.origin,
                gpui::point(bounds.left() + image.width, bounds.top() + image.height),
            );
            if let Err(err) = window.paint_image(
                bounds,
                image_bounds,
                Corners::all(px(0.)),
                image.image,
                0,
                false,
            ) {
                tracing::warn!(row = self.row, "failed to paint image: {err:#}");
            }
        }

        let width;
        let segments: Vec<HitSegment>;
        // Where this line painted its fold marker, if it has one, so a click on
        // the marker can be told from a click on the text.
        let mut fold_marker = None;
        // Whether the roll cue's die pill was painted on this line: the hit record
        // reads the paint, not the request, the same way the chip record does.
        let mut roll_badge_painted = false;
        // What the session-linked readout painted, band and payload (roadmap P7.10):
        // the click acts on this record, so it is filed on the hit line the same
        // frame it is painted.
        let mut gm_painted: Option<GmPainted> = None;
        // How far past the row's text a readout starts: a fold marker already claimed
        // that ground, so the chip steps over it.
        let mut chip_after = px(0.);
        if let Some(table) = self.table.clone() {
            width = px(table.total as f32 * f32::from(self.char_width));
            segments = table
                .cells
                .iter()
                .zip(prepaint.cells.iter())
                .map(|(cell, shaped)| HitSegment {
                    x: self.cell_x(cell.x),
                    line: shaped.line.clone(),
                    map: shaped.map.clone(),
                })
                .collect();
            self.paint_table(bounds, prepaint, &table, window, cx);
        } else {
            let line = prepaint
                .line
                .as_ref()
                .expect("an ordinary line is shaped in prepaint");
            width = self
                .image
                .as_ref()
                .map(|image| image.width)
                .unwrap_or_else(|| line.width());
            segments = vec![HitSegment {
                x: px(0.),
                line: line.clone(),
                map: self.map.clone(),
            }];

            // Selection quad.
            if let Some((s, e)) = self.line_sel {
                let x0 = line.x_for_index(s);
                let x1 = line.x_for_index(e.max(s + 1));
                window.paint_quad(fill(
                    Bounds::from_corners(
                        gpui::point(bounds.left() + x0, bounds.top()),
                        gpui::point(bounds.left() + x1, bounds.bottom()),
                    ),
                    rgb(self.palette.selection),
                ));
            }

            // Run backgrounds (inline code and highlights) are a separate pass
            // over the decoration runs, painted under the glyphs.
            if let Err(err) = line.paint_background(
                bounds.origin,
                px(theme::line_height(self.size)),
                gpui::TextAlign::default(),
                None,
                window,
                cx,
            ) {
                tracing::warn!(row = self.row, "failed to paint line background: {err:#}");
            }

            // A picture sitting inside a line's text is drawn over the room its
            // source left: the room was measured into the line, so the text after
            // the picture already stands past it. Under the glyphs, so a rounding
            // mismatch between the room and the picture costs a pixel of the
            // picture's edge and never a letter.
            for (at, picture) in self.inline_images.iter() {
                let x = line.x_for_index(self.map.index_for_offset(*at));
                let image_bounds = Bounds::from_corners(
                    gpui::point(bounds.left() + x, bounds.top()),
                    gpui::point(
                        bounds.left() + x + picture.width,
                        bounds.top() + picture.height,
                    ),
                );
                if let Err(err) = window.paint_image(
                    bounds,
                    image_bounds,
                    Corners::all(px(0.)),
                    picture.image.clone(),
                    0,
                    false,
                ) {
                    tracing::warn!(row = self.row, "failed to paint embedded image: {err:#}");
                }
            }

            // A roll cue's badge: a pill around a die face, painted over the room its
            // hidden `!r` left. The room was measured into the line, so the expression
            // already stands past it; a click on the pill lands on the marker's first
            // byte, which brings the source back. Under the glyphs like the pictures,
            // so a rounding mismatch between the room and the pill costs a pixel of
            // the pill and never a letter.
            if let Some(at) = self.roll_badge {
                let x = line.x_for_index(self.map.index_for_offset(at));
                let pill_w =
                    px(crate::style::ROLL_BADGE_COLUMNS as f32 * f32::from(self.char_width));
                let pill_h = (px(self.size) * 1.5).min(px(f32::from(bounds.size.height)) - px(2.));
                let top = bounds.top() + (bounds.size.height - pill_h) / 2.;
                let pill = Bounds::from_corners(
                    point(bounds.left() + x, top),
                    point(bounds.left() + x + pill_w, top + pill_h),
                );
                window.paint_quad(quad(
                    pill,
                    Corners::all(pill_h / 2.),
                    transparent_black(),
                    Edges::all(px(1.)),
                    gpui::Hsla::from(rgb(fade(self.palette.ui_border, self.palette.bg, self.dim))),
                    BorderStyle::Solid,
                ));
                // The die face itself, centred in the pill: the gutter's `Mark::Die`,
                // the same shape a readout that ran out of room speaks with, so the
                // note says "dice" one way everywhere.
                let die = px(10.).min(pill_h - px(4.));
                let centre = pill.center();
                marks::paint_mark(
                    marks::Mark::Die,
                    Bounds::from_corners(
                        point(centre.x - die / 2., centre.y - die / 2.),
                        point(centre.x + die / 2., centre.y + die / 2.),
                    ),
                    fade(self.palette.dice, self.palette.bg, self.dim),
                    window,
                );
                roll_badge_painted = true;
            }

            if let Err(err) = line.paint(
                bounds.origin,
                px(theme::line_height(self.size)),
                gpui::TextAlign::default(),
                None,
                window,
                cx,
            ) {
                tracing::warn!(row = self.row, "failed to paint line: {err:#}");
            }

            // Cursor quad.
            if let Some(col) = self.cursor_col {
                let x = line.x_for_index(col);
                let cursor_width = if self.insert {
                    px(1.5)
                } else {
                    let next = line.x_for_index((col + 1).min(self.text.len()));
                    (next - x).max(px(7.))
                };
                let mut cursor_color: gpui::Hsla = rgb(self.palette.cursor).into();
                if self.cursor_dim {
                    cursor_color.a = 0.35;
                }
                window.paint_quad(fill(
                    Bounds::from_corners(
                        gpui::point(bounds.left() + x, bounds.top()),
                        gpui::point(bounds.left() + x + cursor_width, bounds.bottom()),
                    ),
                    cursor_color,
                ));
            }

            // A folded heading is marked in two places. The gutter carries the
            // affordance, right-aligned in the column the way every other gutter mark
            // is; the row's text is followed by the count it hides, because the words
            // are far too wide for a 16 px column. Both ranges toggle the fold.
            if let Some(marker) = prepaint.marker.as_ref() {
                let mut ranges = Vec::new();
                if let Some(glyph) = prepaint.fold_glyph.as_ref() {
                    let x = marks::glyph_x(bounds.left() - crate::style::GUTTER, glyph.width());
                    // Centred vertically in the row, as every path mark is: a heading's
                    // row is taller than the gutter glyph's line, and painting it at the
                    // row's top would hang it off the first line of a wrapped row.
                    let glyph_height = px(theme::line_height(self.gutter_glyph_size()));
                    let top = bounds.top() + (px(self.height()) - glyph_height) / 2.;
                    if let Err(err) = glyph.paint(
                        gpui::point(x, top),
                        px(theme::line_height(self.size)),
                        gpui::TextAlign::default(),
                        None,
                        window,
                        cx,
                    ) {
                        tracing::warn!(row = self.row, "failed to paint fold glyph: {err:#}");
                    }
                    ranges.push((x - bounds.left(), x - bounds.left() + glyph.width()));
                }
                let x = bounds.left() + line.width() + self.char_width;
                if let Err(err) = marker.paint(
                    gpui::point(x, bounds.top()),
                    px(theme::line_height(self.size)),
                    gpui::TextAlign::default(),
                    None,
                    window,
                    cx,
                ) {
                    tracing::warn!(row = self.row, "failed to paint fold marker: {err:#}");
                }
                ranges.push((x - bounds.left(), x - bounds.left() + marker.width()));
                fold_marker = Some(FoldMarker {
                    ranges,
                    line: marker.clone(),
                });
                chip_after = marker.width() + self.char_width;
            }

            // The `!p` readout, after the row's text. It is not buffer text, not part of
            // the piece map, and not a hit target: it says what the numbers mean and asks
            // for nothing back. A long line can run it off the right edge, which is a
            // visual refinement to make with the reader rather than a reason to hide the
            // number — the gutter is the fallback the plan already names.
            if let Some(chip) = prepaint.chip.as_ref() {
                let x = bounds.left() + line.width() + self.char_width + chip_after;
                if let Err(err) = chip.paint(
                    gpui::point(x, bounds.top()),
                    px(theme::line_height(self.size)),
                    gpui::TextAlign::default(),
                    None,
                    window,
                    cx,
                ) {
                    tracing::warn!(row = self.row, "failed to paint dice chip: {err:#}");
                }
            }

            // The session-linked readout (roadmap P7.10), after the row's text and
            // any dice readout. The cue's hint is shaped words; the counter's bar is
            // quads — ruling C, because a block glyph the font does not hold is a
            // tofu box and two quads cannot fail that way. Both fade with the row
            // (EDGE-C10): a dimmed bar is a faded bar, not a hidden one.
            if let Some(prep) = prepaint.gm.as_ref() {
                let x = bounds.left() + line.width() + self.char_width + chip_after;
                match prep {
                    PreparedGm::Cue(shape) => {
                        if let Err(err) = shape.paint(
                            gpui::point(x, bounds.top()),
                            px(theme::line_height(self.size)),
                            gpui::TextAlign::default(),
                            None,
                            window,
                            cx,
                        ) {
                            tracing::warn!(row = self.row, "failed to paint cue chip: {err:#}");
                        }
                        gm_painted = Some(GmPainted {
                            band: (x - bounds.left(), x - bounds.left() + shape.width()),
                            chip: self.gm.clone().expect("the shape came from the chip"),
                        });
                    }
                    PreparedGm::Counter { cells, filled } => {
                        let cell = self.char_width;
                        let h = px(self.size * 0.45);
                        let y = bounds.top() + (px(self.height()) - h) / 2.;
                        let accent = fade(self.palette.callout_warning, self.palette.bg, self.dim);
                        let empty = fade(self.palette.dim, self.palette.bg, self.dim);
                        for i in 0..*cells {
                            let x0 = x + cell * i as f32 + px(0.5);
                            window.paint_quad(fill(
                                Bounds {
                                    origin: gpui::point(x0, y),
                                    size: gpui::Size {
                                        width: cell - px(1.),
                                        height: h,
                                    },
                                },
                                rgb(if i < *filled { accent } else { empty }),
                            ));
                        }
                        gm_painted = Some(GmPainted {
                            band: (x - bounds.left(), x - bounds.left() + cell * *cells as f32),
                            chip: self.gm.clone().expect("the shape came from the chip"),
                        });
                    }
                }
            }
        }

        // Record for hit-testing.
        self.editor.update(cx, |editor, _cx| {
            let hit = HitLine {
                index: self.index,
                start: self.start,
                end: self.end,
                segments,
                width,
                bounds,
                rule: self.rule,
                callout: self.callout.is_some(),
                // Both read the list that was just painted: a callout's box and its kind
                // mark are asked for by different fields, and the tests that hold "one
                // mark per box" are only worth having if they measure the paint.
                callout_mark: self.callout.is_some_and(|kind| {
                    gutter.iter().any(|mark| {
                        matches!(mark, marks::GutterMark::Glyph { mark, .. } if *mark == marks::mark_for(kind))
                    })
                }),
                marked: !self.marks.is_empty(),
                gutter_dot: gutter.iter().any(|mark| {
                    matches!(
                        mark,
                        marks::GutterMark::Glyph {
                            mark: marks::Mark::Dot,
                            ..
                        }
                    )
                }),
                #[cfg(test)]
                turn_bar: self
                    .gutter
                    .iter()
                    .any(|mark| matches!(mark, marks::GutterMark::Bar { .. })),
                dim: self.dim,
                fold_marker,
                chip: prepaint
                    .chip
                    .as_ref()
                    .map(|chip| chip.text.to_string()),
                chip_gutter: prepaint.chip_gutter,
                roll_badge: roll_badge_painted,
                gm: gm_painted,
                caret: self.cursor_col.is_some(),
            };
            // A foreign row answers for the note it was cut from, so it is filed
            // beside the host's records rather than inside them (roadmap P4.0b).
            if self.embed {
                editor.embed_hits.push(hit);
            } else {
                editor.hit_lines.push(hit);
            }
        });
    }
}
