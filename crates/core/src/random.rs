//! The weighted draw over note candidates (roadmap P7.3, `random-plan.md` M1).
//!
//! The vault structure *is* the table (the brainstorm ruling): a query answers with
//! notes, a `weight:` property tilts the pick, and one draw chooses. This module owns
//! only the draw and the weight grammar — the candidate reader is `Db::notes_matching`
//! and the door is `:random` in the app. The generator is the dice crate's own seeded
//! splitmix64 (no new dependency): the same seed picks the same note, which is what
//! lets the app tests pin a pick rather than hope at a probability.

use std::path::PathBuf;

use crate::dice::roll::Rng;

/// What one note's `weight:` text parsed to.
#[derive(Debug, Clone, PartialEq)]
pub enum Weight {
    /// A number. Zero and below exclude the note from the draw (EDGE-R2): a weight
    /// that reads as "never" means never, and the draw counts the exclusion rather
    /// than silently keeping it in the pool.
    Number(f64),
    /// EDGE-R1: text that is not a number. The note still draws — at weight 1 — and
    /// the surface names it, because a typo in a weight should be seen, not punished
    /// by dropping the note or refusing the roll.
    NotANumber,
}

/// Parse one `weight:` value. The props index keeps numbers as numbers, but the
/// grammar must also answer for a hand-edited note the index has not re-read, and
/// for `weight: high` — which is prose, not a number.
#[must_use]
pub fn parse_weight(raw: &str) -> Weight {
    match raw.trim().parse::<f64>() {
        Ok(v) if v.is_finite() => Weight::Number(v),
        _ => Weight::NotANumber,
    }
}

/// One candidate for the draw: the note and the raw text of its `weight:` property,
/// `None` when the note carries none (weight 1, unremarkable).
#[derive(Debug)]
pub struct Candidate<'a> {
    /// The note, in whatever space the caller lives in — the door speaks vault-relative.
    pub path: PathBuf,
    /// The `weight:` text, if the note has one.
    pub weight: Option<&'a str>,
}

/// What one draw decided, in the parts a receipt is built from.
#[derive(Debug, Clone, PartialEq)]
pub struct Draw {
    /// The chosen note.
    pub picked: PathBuf,
    /// How many candidates were offered.
    pub pool: usize,
    /// Candidates whose `weight:` was not a number (they drew at 1; EDGE-R1 names them).
    pub weightless: Vec<PathBuf>,
    /// Candidates excluded by a weight of zero or below (EDGE-R2 counts them).
    pub excluded: usize,
}

/// Draw one candidate by cumulative weight.
///
/// Returns `None` when nothing can draw: no candidates at all, or every candidate
/// excluded by its weight. The door distinguishes those in its own words (EDGE-R3
/// refuses an empty query answer before the draw is ever asked).
#[must_use]
pub fn draw(candidates: &[Candidate<'_>], rng: &mut Rng) -> Option<Draw> {
    let pool = candidates.len();
    let mut weightless = Vec::new();
    let mut excluded = 0usize;
    // (path, weight) per surviving candidate, in the caller's order so a fixed seed
    // is a fixed pick.
    let mut live: Vec<(PathBuf, f64)> = Vec::with_capacity(pool);
    for c in candidates {
        let w = match c.weight {
            None => 1.0,
            Some(raw) => match parse_weight(raw) {
                Weight::Number(v) => v,
                Weight::NotANumber => {
                    weightless.push(c.path.clone());
                    1.0
                }
            },
        };
        if w <= 0.0 {
            excluded += 1;
            continue;
        }
        live.push((c.path.clone(), w));
    }
    if live.is_empty() {
        return None;
    }
    let total: f64 = live.iter().map(|(_, w)| w).sum();
    // A uniform fraction in [0, total) from the dice generator: `die(u32::MAX)` is
    // 1..=u32::MAX, so subtracting 1 and scaling is exact enough for any weight a
    // GM writes and needs no second generator.
    let spin = rng.die(u32::MAX);
    let target = (u64::from(spin) - 1) as f64 / (u32::MAX as f64) * total;
    let mut running = 0.0;
    let mut picked = None;
    for (path, w) in &live {
        running += w;
        if target < running {
            picked = Some(path.clone());
            break;
        }
    }
    // Floating-point drift can land the target exactly at the total; the last live
    // candidate owns the remainder rather than the draw returning None on a full pool.
    let picked = picked.or_else(|| live.last().map(|(p, _)| p.clone()))?;
    Some(Draw {
        picked,
        pool,
        weightless,
        excluded,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    fn cand<'a>(path: &str, weight: Option<&'a str>) -> Candidate<'a> {
        Candidate {
            path: PathBuf::from(path),
            weight,
        }
    }

    #[test]
    fn a_weight_of_one_is_the_default_and_needs_no_property() {
        let cands = [cand("a.md", None), cand("b.md", None)];
        let d = draw(&cands, &mut Rng::seeded(1)).expect("two candidates always draw");
        assert_eq!(d.pool, 2);
        assert!(d.weightless.is_empty());
        assert_eq!(d.excluded, 0);
    }

    #[test]
    fn the_same_seed_picks_the_same_note() {
        // Pinned to the exact pick, not just to self-consistency: the whole pipeline
        // (order, cumulative scan, the fraction from `die`) has to agree with the seed.
        let cands = [
            cand("a.md", None),
            cand("b.md", Some("3")),
            cand("c.md", Some("0.5")),
        ];
        let first = draw(&cands, &mut Rng::seeded(777)).unwrap();
        let second = draw(&cands, &mut Rng::seeded(777)).unwrap();
        assert_eq!(first.picked, second.picked);
        assert_eq!(
            first.picked,
            std::path::Path::new("b.md"),
            "seed 777 lands on the heavy note"
        );
    }

    #[test]
    fn a_heavy_weight_wins_the_overwhelming_share() {
        // 98 of 100 draws go to the heavy note. A probability claim, but pinned by
        // seed: the same seed gives the same 100 draws on every platform.
        let cands = [cand("light.md", Some("1")), cand("heavy.md", Some("99"))];
        let mut heavy = 0;
        for seed in 0..100 {
            let d = draw(&cands, &mut Rng::seeded(seed)).unwrap();
            if d.picked == Path::new("heavy.md") {
                heavy += 1;
            }
        }
        assert!(heavy >= 90, "the heavy note won {heavy} of 100");
    }

    #[test]
    fn a_weight_that_is_not_a_number_draws_at_one_and_says_so() {
        let cands = [cand("ok.md", None), cand("oops.md", Some("high"))];
        let d = draw(&cands, &mut Rng::seeded(5)).unwrap();
        assert_eq!(d.weightless, vec![PathBuf::from("oops.md")]);
        assert_eq!(d.excluded, 0);
    }

    #[test]
    fn zero_and_negative_weights_are_excluded_and_counted() {
        let cands = [
            cand("in.md", None),
            cand("out.md", Some("0")),
            cand("also-out.md", Some("-2")),
        ];
        let d = draw(&cands, &mut Rng::seeded(9)).unwrap();
        assert_eq!(d.excluded, 2);
        assert_eq!(d.picked, PathBuf::from("in.md"));
    }

    #[test]
    fn a_pool_excluded_whole_draws_nothing() {
        let cands = [cand("out.md", Some("0")), cand("also.md", Some("-1"))];
        assert!(draw(&cands, &mut Rng::seeded(3)).is_none());
    }

    #[test]
    fn no_candidates_draw_nothing() {
        assert!(draw(&[], &mut Rng::seeded(3)).is_none());
    }

    #[test]
    fn a_single_candidate_wins_any_spin() {
        let cands = [cand("only.md", Some("0.001"))];
        for seed in 0..20 {
            let d = draw(&cands, &mut Rng::seeded(seed)).unwrap();
            assert_eq!(d.picked, PathBuf::from("only.md"));
        }
    }

    #[test]
    fn a_weight_of_infinity_is_not_a_number() {
        // `parse::<f64>` accepts "inf"; a weight of infinity would swallow the pool,
        // so it falls to the not-a-number path (draws at 1, named).
        let cands = [cand("silly.md", Some("inf"))];
        let d = draw(&cands, &mut Rng::seeded(4)).unwrap();
        assert_eq!(d.weightless, vec![PathBuf::from("silly.md")]);
    }

    #[test]
    fn parse_weight_trims_and_reads_decimals() {
        assert_eq!(parse_weight(" 2.5 "), Weight::Number(2.5));
        assert_eq!(parse_weight("nan"), Weight::NotANumber);
    }
}
