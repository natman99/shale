//! Dice: the grammar a `!p` line spells, the exact arithmetic behind it (roadmap P7.9,
//! `surfaces-plan.md`), and the `!r` roll with its write-back (roadmap P7.2).
//!
//! The probability half is pure — no window, no buffer, no database — because the thing
//! it answers is a property of an expression, not an event: `2d8+4 vs AC16` has a hit
//! chance whether or not anyone rolls it. The roll half is about the event: it happens
//! once, and its result is written back into the line as plain text, so the file stays
//! the source of truth and the `rolls` table stays a rebuildable cache of it.
//!
//! **Exact, not sampled.** Every count is an integer until the last division, so the chip
//! that says 40% means exactly 8 outcomes in 20 and a test can say so. The brainstorm ruled
//! pure Rust and no crate, and the two pieces that could have come from a crate — the
//! convolution and the keep/drop order statistics — are the two the tests pin.
//!
//! ## What is deliberately not a goal
//!
//! This is not a probability calculator with a menu. Improved-crit ranges, exploding dice,
//! rerolls and dice pools the grammar does not spell are refused rather than invented
//! (ruled 2026-11-12: "there are websites for that"). A roll too wide to compute exactly
//! refuses out loud instead of hanging, because this runs at render time.

pub mod dist;
pub mod parse;
pub mod report;
pub mod roll;
pub mod stats;

pub use dist::{DistError, Distribution};
pub use parse::{
    Dice, Expression, Keep, ParseError, REQUEST, ROLL_REQUEST, Roll, Target, TargetWord, Term,
    parse, parse_roll, request, roll_request,
};
pub use roll::{
    ARROW, Annotation, Outcome, Rng, TermRoll, annotation, read_annotation, roll, set_annotation,
    split_annotation, verdict,
};
pub use stats::{Advantage, Check, Stats};

/// The largest number of dice one term may roll. Past this the distribution is either
/// meaningless to a reader or too wide to compute at render time, and the honest answer is
/// a refusal that names the number.
pub const MAX_DICE: u32 = 100;

/// The largest die any term may have. `d1000` is a real thing a table can use; `d100000`
/// is a way to make the app think for a long time.
pub const MAX_SIDES: u32 = 1000;

/// A percentage with a decimal only when it needs one. `75%` reads better than `75.0%`,
/// and `24.3%` is worth the extra glyph because rounding it to `24%` would be a lie about
/// what the dice can do. The chip and the report both say numbers this way, so a reader
/// never sees `40%` on one surface and `40.0%` on the other.
#[must_use]
pub fn percent(chance: f64) -> String {
    let scaled = chance * 100.0;
    if (scaled - scaled.round()).abs() < 0.05 {
        format!("{}%", scaled.round() as i64)
    } else {
        format!("{:.1}%", scaled)
    }
}

/// The same rule for an average.
#[must_use]
pub fn number(value: f64) -> String {
    if (value - value.round()).abs() < 0.05 {
        format!("{}", value.round() as i64)
    } else {
        format!("{:.1}", value)
    }
}
