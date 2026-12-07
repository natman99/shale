//! The random draw's door (roadmap P7.3, `random-plan.md` M2).
//!
//! `:random [filter]` asks the operator grammar which notes are candidates, reads
//! their `weight:` properties from the props index, and draws one — the vault
//! structure *is* the table, and this door only walks to it. The draw itself and the
//! weight grammar live in `shale_core::random`; this file is the door, the refusals,
//! and the receipt.
//!
//! The rulings it ships on (Q1–Q4, 2026-12-07): a bare `:random` draws from every
//! note in the vault and the receipt says so; the draw is an ordinary `open_note`,
//! so the jump chain and the steal rule treat it like any other opening; the pick
//! lands immediately (the spin is M3, not here).

use gpui::{Context, Window};
use shale_core::random::Candidate;
use shale_core::vault::rel_text;
use std::collections::HashMap;
use std::path::PathBuf;

use crate::acts::RandomNote;

use super::Workspace;

/// The test door for the draw's generator: a window carrying this global draws the
/// same note every time (EDGE-R7 — app tests pin the pick by seed, never at a
/// probability). Production leaves it unset and draws from the clock.
pub(crate) struct DrawSeed(pub(crate) u64);

impl gpui::Global for DrawSeed {}

impl Workspace {
    /// The palette row and the bare `:random`: the filter is empty, which is the
    /// ruled "draw from every note" form (Q1).
    pub(crate) fn random_note(
        &mut self,
        _: &RandomNote,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.random_command(String::new(), cx);
    }

    /// `:random [filter]` — the filter is the operator grammar (`tag:`, `path:`,
    /// `link:`, `prop:key<op>value`, `modified:`), ANDed; anything else the grammar
    /// can see is refused in the grammar's own words.
    pub(crate) fn random_command(&mut self, filter: String, cx: &mut Context<Self>) {
        let q = shale_core::query::parse(&filter);

        // A token shaped like an operator and not one is said, not drawn — the
        // picker's rule, in the picker's words, so the two doors cannot disagree
        // about the same typo.
        if !q.unknown.is_empty() {
            let token = q.unknown.join(" ");
            self.say(
                format!("not an operator: {token}  (tag: path: link: prop: modified:)"),
                cx,
            );
            return;
        }

        // Bare words search lines; the draw chooses *notes*. A word is not a note
        // filter, and guessing ("did you mean tag:orc?") is the silent-wrong answer.
        if q.text.is_some() {
            self.say(
                "the draw picks notes — filter with tag:, path:, link:, prop: or \
                 modified:, or type nothing for the whole vault",
                cx,
            );
            return;
        }

        // Operators are questions about the index (EDGE-R8): no index, no draw.
        let db = match self.db.as_ref() {
            Some(db) => db.clone(),
            None => {
                self.say(
                    "the draw reads the vault index, and this vault has none \
                     (index.enabled in .shale/config.toml)",
                    cx,
                );
                return;
            }
        };

        let paths = match db.notes_matching(&q) {
            Ok(paths) => paths,
            Err(err) => {
                self.say(format!("the vault index could not answer: {err:#}"), cx);
                return;
            }
        };
        if paths.is_empty() {
            // EDGE-R3: an empty answer is the grammar's empty answer. No draw, and
            // no quiet fallback to "all notes instead".
            self.say("nothing matches — no draw", cx);
            return;
        }

        // One statement for every `weight:`, not one per candidate — the same shape
        // as the alias reader.
        let weights: HashMap<PathBuf, String> = match db.prop_values("weight") {
            Ok(rows) => rows.into_iter().collect(),
            Err(err) => {
                self.say(format!("the vault index could not answer: {err:#}"), cx);
                return;
            }
        };
        let candidates: Vec<Candidate> = paths
            .iter()
            .map(|path| Candidate {
                path: path.clone(),
                weight: weights.get(path).map(String::as_str),
            })
            .collect();

        let mut rng = match cx.try_global::<DrawSeed>() {
            Some(seed) => shale_core::dice::Rng::seeded(seed.0),
            None => shale_core::dice::Rng::from_clock(),
        };
        let draw = match shale_core::random::draw(&candidates, &mut rng) {
            Some(draw) => draw,
            None => {
                self.say("every candidate was excluded by its weight — no draw", cx);
                return;
            }
        };

        // The pick opens like any other opening: the pane with the keyboard, the
        // jump chain fed, the steal rule honored. The draw chose *which*; everything
        // else is the ordinary door.
        self.open_note(&draw.picked, cx);

        let mut receipt = format!("{} — {} candidates", rel_text(&draw.picked), draw.pool);
        if !draw.weightless.is_empty() {
            receipt.push_str(&format!(", {} without a number", draw.weightless.len()));
        }
        if draw.excluded > 0 {
            receipt.push_str(&format!(", {} excluded", draw.excluded));
        }
        self.say(receipt, cx);
    }
}
