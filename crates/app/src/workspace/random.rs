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
//! so the jump chain and the steal rule treat it like any other opening; and the
//! pick arrives through the spin (M3) — the pool cycling the status line for ~0.5 s,
//! the second chrome motion token, ruled into `design-language.md` §7.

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
        // else is the ordinary door. The spin (M3, Q4) runs first: the pool cycles
        // through the status line for ~0.5 s before the pick lands, and a pool of
        // one has nothing to cycle.
        let receipt = Self::draw_receipt(&draw);
        let pool_names: Vec<String> = candidates.iter().map(|c| rel_text(&c.path)).collect();
        if pool_names.len() < 2 {
            self.open_note(&draw.picked, cx);
            self.say(receipt, cx);
            return;
        }
        // The cycle walks the pool from a spun-off offset: what flashes past is
        // the real candidate list, in its real order, starting somewhere the
        // draw's own generator chose.
        let offset = rng.die(pool_names.len() as u32) as usize - 1;
        let cycle: Vec<String> = (0..crate::style::MOTION_DRAW_STEPS)
            .map(|i| pool_names[(offset + i) % pool_names.len()].clone())
            .collect();
        let picked = draw.picked;
        let entity = cx.entity().clone();
        let spin = cx.spawn(async move |_, cx| {
            for name in cycle {
                entity.update(cx, |ws, cx| ws.say(format!("drawing… {name}"), cx));
                cx.background_executor()
                    .timer(crate::style::MOTION_DRAW_STEP)
                    .await;
            }
            entity.update(cx, |ws, cx| {
                ws.open_note(&picked, cx);
                ws.say(receipt, cx);
            });
        });
        // Holding the task is what keeps the spin alive; dropping it cancels.
        self.draw_spin = Some(spin);
    }

    /// The receipt: what was drawn, how big the pool was, and what the weights
    /// did — the counts EDGE-R1 and EDGE-R2 promise are visible.
    fn draw_receipt(draw: &shale_core::random::Draw) -> String {
        let mut receipt = format!("{} — {} candidates", rel_text(&draw.picked), draw.pool);
        if !draw.weightless.is_empty() {
            receipt.push_str(&format!(", {} without a number", draw.weightless.len()));
        }
        if draw.excluded > 0 {
            receipt.push_str(&format!(", {} excluded", draw.excluded));
        }
        receipt
    }
}
