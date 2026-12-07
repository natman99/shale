//! The callout marks: the drawn glyph that says **what kind** a callout box is.
//!
//! A callout's type is carried entirely by colour today. Live preview hides the `>`
//! markers and the `[!type]` header (`design-language.md` §8's "second channel" case),
//! leaving a 2px bar — and the palette maps 14 kinds onto 10 colours, with four pairs
//! sharing one outright (`info`/`todo`, `abstract`/`example`, `tip`/`success`,
//! `danger`/`bug`) and `other` landing on the same blue as `info`. So a reader who is
//! colourblind, or on a theme where two of these sit close, cannot tell a `warning` from
//! a `failure` or a `todo` from an `info`. The mark is the second channel, and the
//! invariant the tests hold is that **kinds sharing a colour never share a mark**.
//!
//! **The mark lives in the note's gutter** — [`crate::style::GUTTER`], a column of blank
//! note inside the editor's scroll clip — rather than on the callout's 2 px bar, which
//! carries nothing, or outside the clip, where gpui would crop it. A mark floating just
//! left of a box reads as a label *for* the box. It is drawn once, on the box's header
//! row, because a mark on every row would be a stripe of glyphs down the margin.
//!
//! This module is therefore also the gutter's placement layer: [`glyph_x`] is where
//! anything hung there is positioned from, and the folded heading's disclosure glyph
//! ([`crate::style::GLYPH_COLLAPSED`], the file tree's own) is painted through it. A
//! later gutter feature takes the same reference point instead of measuring against the
//! text, and the gutter tests in `line::tests` hold the column's bounds for all of them.
//!
//! The shapes are Lucide's vocabulary (`triangle-alert`, `circle-check`, `octagon`,
//! `quote`) reduced to what survives at [`MARK_SIZE`]. Lucide draws 24px line art with a
//! 2px stroke; at 8px that stroke is under a pixel and gpui's stroker has no round caps
//! to fall back on, so the marks here are filled where Lucide would outline, and outlined
//! only where the outline *is* the distinction (a `todo` box against a `note` dot). They
//! are hand-built from polygons rather than parsed from Lucide's SVG for the same reason:
//! a dozen 8px glyphs are cheaper and more predictable to state as points than to
//! transcribe path data and rescale.

use gpui::{Bounds, PathBuilder, Pixels, Point, Size, Window, fill, point, px, rgb};
use shale_core::mdstyle::CalloutKind;

/// The side of the square a mark is drawn in, and the air it keeps from the text, both
/// from [`crate::style`] — the gutter is a shared column, so its dimensions are not this
/// module's to invent.
use crate::style::{GUTTER, MARK_GUT, MARK_SIZE};

/// The weight of an outlined mark's rule.
///
/// Heavier than the window's hairlines for the same reason the key chips are
/// (`crate::style::CHIP_RULE`): at this size a 1 px outline disappears into the fill it
/// is supposed to contrast with.
const MARK_RULE: Pixels = px(1.5);

/// The shape a callout kind is drawn with.
///
/// Thirteen shapes for fourteen kinds: `note` and `other` deliberately share one, because
/// an unrecognised type is drawn as a note and its visible title is the reader's only
/// clue (`CalloutKind::Other`). Every other pair that shares a palette colour is told
/// apart here.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Mark {
    /// A filled disc: the neutral one, and the one an unknown type falls back to.
    Dot,
    /// A ring. `info`, against `todo`'s [`Mark::Box`] in the same colour.
    Ring,
    /// An outlined square. `todo`, which is a checkbox in every callout syntax.
    Box,
    /// Three horizontal rules. `abstract`: a summary is a run of lines.
    Bars,
    /// A filled diamond. `example`, against `abstract` in the same colour.
    Diamond,
    /// An outlined diamond. `question`.
    DiamondOutline,
    /// A filled triangle. `tip`, against `success`'s [`Mark::Check`] in the same colour.
    Triangle,
    /// A tick. `success`.
    Check,
    /// An outlined triangle: the universal warning shape, and the one Lucide names
    /// `triangle-alert`. `warning`.
    Alert,
    /// Two crossing strokes. `failure`.
    Cross,
    /// A filled octagon — a stop sign. `danger`, against `bug`'s [`Mark::Square`] in the
    /// same colour.
    Octagon,
    /// A filled square. `bug`.
    Square,
    /// Two vertical rules. `quote`, the blockquote mark.
    DoubleBar,
    /// An outlined square with two pips: a die. The dice readout's mark (roadmap P4.15),
    /// used only when the number itself has nowhere to go — it says "this line was worked
    /// out" and the hover card gives the figure.
    Die,
    /// A flag on a pole. `cue` (roadmap P7.10): a stagehand's flag — the cue is called,
    /// then it happens. Against `tip`/`success`'s triangle and check in the same colour.
    Flag,
    /// A ring with one hand: a clock face. `counter` (roadmap P7.10), a countdown,
    /// against `warning`'s alert triangle in the same amber, and against `info`'s bare
    /// ring by the hand.
    Clock,
}

/// The mark a callout kind is drawn with.
pub(crate) fn mark_for(kind: CalloutKind) -> Mark {
    match kind {
        CalloutKind::Note => Mark::Dot,
        // "Drawn like a note": Obsidian does not know this type, so it takes the note's
        // neutral mark and colour, and the title text is what tells the reader what it is.
        CalloutKind::Other => Mark::Dot,
        CalloutKind::Info => Mark::Ring,
        CalloutKind::Todo => Mark::Box,
        CalloutKind::Abstract => Mark::Bars,
        CalloutKind::Example => Mark::Diamond,
        CalloutKind::Tip => Mark::Triangle,
        CalloutKind::Success => Mark::Check,
        CalloutKind::Question => Mark::DiamondOutline,
        CalloutKind::Warning => Mark::Alert,
        CalloutKind::Failure => Mark::Cross,
        CalloutKind::Danger => Mark::Octagon,
        CalloutKind::Bug => Mark::Square,
        CalloutKind::Quote => Mark::DoubleBar,
        CalloutKind::Cue => Mark::Flag,
        CalloutKind::Counter => Mark::Clock,
    }
}

/// The x a gutter mark of `width` starts at, given the **gutter's** left edge rather
/// than the text's.
///
/// Hung on the **text side** of the column, keeping [`crate::style::MARK_GUT`] clear of
/// the first glyph. Every mark in the gutter — a callout's kind glyph, a folded
/// heading's disclosure, a line number or a changed-line rule added later — is placed
/// from here, so nothing is measured against the box it labels and the layout and the
/// painting cannot drift apart.
///
/// A mark wider than [`GUTTER`] minus [`MARK_GUT`] reaches past the column's left edge,
/// which is the editor's own clip boundary: gpui crops it there without an error.
pub(crate) fn glyph_x(gutter_left: Pixels, width: Pixels) -> Pixels {
    gutter_left + GUTTER - MARK_GUT - width
}

/// Where a gutter mark goes, given the **gutter's** left edge rather than the text's.
///
/// Centred vertically in the row and, horizontally, exactly where [`glyph_x`] puts a
/// mark [`MARK_SIZE`] wide.
pub(crate) fn mark_box(gutter_left: Pixels, row_top: Pixels, row_height: Pixels) -> Bounds<Pixels> {
    Bounds {
        origin: Point {
            x: glyph_x(gutter_left, MARK_SIZE),
            y: row_top + (row_height - MARK_SIZE) / 2.,
        },
        size: Size {
            width: MARK_SIZE,
            height: MARK_SIZE,
        },
    }
}

/// What a row hangs in the gutter.
///
/// The column is 16 px wide and a mark is [`MARK_SIZE`], so it holds **one glyph** and
/// any number of rules. [`paint_gutter`] therefore paints every [`GutterMark::Bar`]
/// (they share one right-aligned edge and simply overlap) and then the **first** glyph
/// in the list, ignoring the rest: a row that wants two glyphs to speak at once has to
/// choose, and the choice is made by ordering the list, not by a rule buried in the
/// painter. That is also how a new tenant decides what it yields to — a dirty dot that
/// arrives after a callout's kind glyph loses, and the tab's dot still carries the news.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum GutterMark {
    /// A shape from this module's vocabulary, centred in the row.
    Glyph { mark: Mark, color: u32 },
    /// A rule down the row's whole height: a proposal's bar, a changed-line rule.
    Bar { width: Pixels, color: u32 },
}

/// Paint a row's gutter marks, placed by the one rule every tenant uses.
///
/// `gutter_left` is the **gutter's** left edge (a line element's `bounds` starts at the
/// text column, so callers pass `bounds.left() - GUTTER`), and the row's height is
/// passed rather than derived, because a wrapped row's element is taller than one line
/// and a mark centred in the row is not a mark hung off its first line.
///
/// Not everything in the gutter is on this path yet: a folded heading's disclosure
/// ([`crate::style::GLYPH_COLLAPSED`]) is a *shaped glyph* rather than a path, and it
/// also records a click range that toggles the fold, so it is painted where that range
/// is recorded. It belongs here too, and moving it is the job of whoever next needs the
/// column — which is the point of the list.
pub(crate) fn paint_gutter(
    marks: &[GutterMark],
    gutter_left: Pixels,
    row_top: Pixels,
    row_height: Pixels,
    window: &mut Window,
) {
    for mark in marks
        .iter()
        .filter(|mark| matches!(mark, GutterMark::Bar { .. }))
    {
        let GutterMark::Bar { width, color } = *mark else {
            continue;
        };
        let x = glyph_x(gutter_left, width);
        window.paint_quad(fill(
            Bounds::from_corners(point(x, row_top), point(x + width, row_top + row_height)),
            rgb(color),
        ));
    }
    if let Some(GutterMark::Glyph { mark, color }) = marks
        .iter()
        .find(|mark| matches!(mark, GutterMark::Glyph { .. }))
    {
        paint_mark(
            *mark,
            mark_box(gutter_left, row_top, row_height),
            *color,
            window,
        );
    }
}

/// The box a mark is drawn in, as a corner-to-corner pair for the polygon helpers.
#[derive(Debug, Clone, Copy)]
struct Frame {
    x: f32,
    y: f32,
    s: f32,
}

impl Frame {
    fn new(b: Bounds<Pixels>) -> Self {
        Self {
            x: f32::from(b.origin.x),
            y: f32::from(b.origin.y),
            s: f32::from(b.size.width),
        }
    }

    /// A point at a fraction along the frame, so each shape is stated once and scales
    /// with [`MARK_SIZE`] instead of being re-measured if the size changes.
    fn p(&self, fx: f32, fy: f32) -> Point<Pixels> {
        point(px(self.x + self.s * fx), px(self.y + self.s * fy))
    }
}

/// Paint one callout mark in `color`.
pub(crate) fn paint_mark(mark: Mark, at: Bounds<Pixels>, color: u32, window: &mut Window) {
    let f = Frame::new(at);
    let color = rgb(color);
    match mark {
        Mark::Dot => polygon(&circle(f, 0.38), true, color, window),
        Mark::Ring => polygon(&circle(f, 0.36), false, color, window),
        Mark::Box => polygon(
            &[
                f.p(0.12, 0.12),
                f.p(0.88, 0.12),
                f.p(0.88, 0.88),
                f.p(0.12, 0.88),
            ],
            false,
            color,
            window,
        ),
        Mark::Square => polygon(
            &[
                f.p(0.18, 0.18),
                f.p(0.82, 0.18),
                f.p(0.82, 0.82),
                f.p(0.18, 0.82),
            ],
            true,
            color,
            window,
        ),
        Mark::Diamond => diamond(f, true, color, window),
        Mark::DiamondOutline => diamond(f, false, color, window),
        Mark::Triangle => polygon(
            &[f.p(0.5, 0.1), f.p(0.92, 0.86), f.p(0.08, 0.86)],
            true,
            color,
            window,
        ),
        Mark::Alert => polygon(
            &[f.p(0.5, 0.08), f.p(0.94, 0.88), f.p(0.06, 0.88)],
            false,
            color,
            window,
        ),
        Mark::Check => stroke(
            &[f.p(0.14, 0.55), f.p(0.4, 0.8), f.p(0.88, 0.2)],
            color,
            window,
        ),
        Mark::Cross => {
            stroke(&[f.p(0.18, 0.18), f.p(0.82, 0.82)], color, window);
            stroke(&[f.p(0.82, 0.18), f.p(0.18, 0.82)], color, window);
        }
        Mark::Octagon => {
            // A regular octagon, flat-side up: the stop-sign silhouette survives at 8 px
            // where a twelve-sided "almost circle" would not read as anything.
            let cut = 0.31;
            polygon(
                &[
                    f.p(cut, 0.06),
                    f.p(1. - cut, 0.06),
                    f.p(0.94, cut),
                    f.p(0.94, 1. - cut),
                    f.p(1. - cut, 0.94),
                    f.p(cut, 0.94),
                    f.p(0.06, 1. - cut),
                    f.p(0.06, cut),
                ],
                true,
                color,
                window,
            );
        }
        Mark::Bars => {
            for fy in [0.24, 0.5, 0.76] {
                stroke(&[f.p(0.1, fy), f.p(0.9, fy)], color, window);
            }
        }
        Mark::DoubleBar => {
            for fx in [0.3, 0.7] {
                stroke(&[f.p(fx, 0.14), f.p(fx, 0.86)], color, window);
            }
        }
        Mark::Die => {
            // The outline carries the shape at 8 px; the pips only confirm it at a
            // distance, so they are set on the diagonal where a squashed square still
            // reads as a die rather than as `bug`'s filled square.
            polygon(
                &[
                    f.p(0.08, 0.08),
                    f.p(0.92, 0.08),
                    f.p(0.92, 0.92),
                    f.p(0.08, 0.92),
                ],
                false,
                color,
                window,
            );
            for (fx, fy) in [(0.31, 0.31), (0.69, 0.69)] {
                polygon(&pip(f, fx, fy, 0.13), true, color, window);
            }
        }
        Mark::Flag => {
            // The pole alone would read as a caret at 8 px, so the flag has to be
            // wide enough to be the shape: it reaches past the pole's midpoint.
            stroke(&[f.p(0.22, 0.06), f.p(0.22, 0.94)], color, window);
            polygon(
                &[f.p(0.22, 0.1), f.p(0.88, 0.28), f.p(0.22, 0.46)],
                true,
                color,
                window,
            );
        }
        Mark::Clock => {
            // The ring is `info`'s; the hand is the difference, and at 8 px one hand
            // is what a clock is. Two hands smear into the ring.
            polygon(&circle(f, 0.36), false, color, window);
            stroke(
                &[f.p(0.5, 0.5), f.p(0.5, 0.26), f.p(0.66, 0.56)],
                color,
                window,
            );
        }
    }
}

/// A small filled circle away from the frame's centre — the pips of [`Mark::Die`].
/// [`circle`] is centred, and a die's whole message is where its pips sit.
fn pip(f: Frame, fx: f32, fy: f32, radius: f32) -> Vec<Point<Pixels>> {
    (0..12)
        .map(|i| {
            let a = std::f32::consts::TAU * i as f32 / 12.;
            point(
                px(f.x + f.s * (fx + radius * a.cos())),
                px(f.y + f.s * (fy + radius * a.sin())),
            )
        })
        .collect()
}

fn diamond(f: Frame, filled: bool, color: gpui::Rgba, window: &mut Window) {
    polygon(
        &[
            f.p(0.5, 0.08),
            f.p(0.92, 0.5),
            f.p(0.5, 0.92),
            f.p(0.08, 0.5),
        ],
        filled,
        color,
        window,
    );
}

/// A round mark, as a twelve-point polygon.
///
/// `PathBuilder` has `arc_to`, but a dodecagon tessellates identically and is smooth
/// enough at [`MARK_SIZE`] that the faceting is invisible; the fewer moving parts in the
/// one place a build can fail, the better.
fn circle(f: Frame, radius: f32) -> Vec<Point<Pixels>> {
    (0..12)
        .map(|i| {
            let a = std::f32::consts::TAU * i as f32 / 12.;
            point(
                px(f.x + f.s * (0.5 + radius * a.cos())),
                px(f.y + f.s * (0.5 + radius * a.sin())),
            )
        })
        .collect()
}

/// A closed polygon, filled or outlined.
fn polygon(points: &[Point<Pixels>], filled: bool, color: gpui::Rgba, window: &mut Window) {
    let mut builder = if filled {
        PathBuilder::fill()
    } else {
        PathBuilder::stroke(MARK_RULE)
    };
    for (i, point) in points.iter().enumerate() {
        if i == 0 {
            builder.move_to(*point);
        } else {
            builder.line_to(*point);
        }
    }
    builder.close();
    paint(builder, color, window);
}

/// An open polyline, always outlined: the marks that are strokes (a tick, a cross, a
/// set of bars) have no fill to speak of.
fn stroke(points: &[Point<Pixels>], color: gpui::Rgba, window: &mut Window) {
    let mut builder = PathBuilder::stroke(MARK_RULE);
    for (i, point) in points.iter().enumerate() {
        if i == 0 {
            builder.move_to(*point);
        } else {
            builder.line_to(*point);
        }
    }
    paint(builder, color, window)
}

/// Hand a built path to gpui.
///
/// A path that fails to tessellate draws **nothing at all** — gpui has no fallback box —
/// so a malformed mark would look like a missing glyph in the app and like nothing at all
/// in a test. These shapes are a dozen points each, nowhere near lyon's vertex ceiling, so
/// a failure here is a mistake in this file: said loudly where the tests will trip on it,
/// without taking the user's window down with it.
fn paint(builder: PathBuilder, color: gpui::Rgba, window: &mut Window) {
    match builder.build() {
        Ok(path) => window.paint_path(path, color),
        Err(error) => debug_assert!(false, "the callout mark failed to build: {error:?}"),
    }
}
