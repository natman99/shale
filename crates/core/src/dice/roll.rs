//! The `!r` event: rolling dice, and the annotation the roll writes back into the line
//! (roadmap P7.2).
//!
//! Where the rest of `dice` answers questions about an expression without rolling
//! anything, this module is deliberately about the *event*: a roll happens once, its
//! result lands in the source as plain text (`!r 1d20+5 → 17 [12, +5]`), and nothing
//! re-rolls it silently. Re-rendering reads the annotation; only `:roll` rolls. That is
//! the brainstorm's determinism ruling, and it is why the file — not the database, not a
//! cache — stays the single source of truth: the annotation survives export, a crash,
//! and a deleted `shale.db`.
//!
//! The generator is a splitmix64 seeded from the clock, not a crate: dice need
//! *unremarkable* numbers, and the lean-dependency rule says a hundred lines of std
//! beat a dependency for that. The seed mixes the clock with an address bit so two rolls
//! in the same nanosecond still differ.

use crate::dice::parse::{Keep, Roll, Target, TargetWord};

/// The arrow that separates a roll line from its written-back result.
pub const ARROW: char = '→';

/// A small deterministic generator (splitmix64), seeded from the clock in production and
/// from a fixed number in tests, where "the roll kept the highest three" has to be a
/// fact the test can pin rather than a coin flip it hopes for.
pub struct Rng {
    /// The generator's whole state.
    state: u64,
}

impl Rng {
    /// A generator at a fixed point — the test door.
    #[must_use]
    pub fn seeded(seed: u64) -> Self {
        Self { state: seed }
    }

    /// A generator nobody can predict: the clock's nanoseconds, mixed with the address
    /// of a stack local so two calls in the same nanosecond still part ways.
    #[must_use]
    pub fn from_clock() -> Self {
        use std::time::{SystemTime, UNIX_EPOCH};
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0);
        let probe = 0u8;
        let addr = &probe as *const u8 as u64;
        Self::seeded(nanos ^ addr.rotate_left(17))
    }

    fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// One die, 1 through `sides`. The modulo bias against 2⁶⁴ is one part in
    /// 10¹⁶ for a d1000 — smaller than any die at any table can notice.
    #[must_use]
    pub fn die(&mut self, sides: u32) -> u32 {
        1 + (self.next_u64() % sides as u64) as u32
    }
}

/// One term's roll: every face that landed, split by the keep clause.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TermRoll {
    /// Every die as it fell, in roll order.
    pub faces: Vec<u32>,
    /// The dice that reach the total. Ordered by the keep clause — highest-first for
    /// `kh`, lowest-first for `kl`, roll order when nothing was dropped — so the
    /// annotation reads the way the ruling wrote it: `[6, 5, 4, +3 | 1]`.
    pub kept: Vec<u32>,
    /// The dice the keep clause dropped, same ordering.
    pub dropped: Vec<u32>,
}

/// The result of one roll of one expression.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outcome {
    /// One entry per term, in the order the line wrote them.
    pub terms: Vec<TermRoll>,
    /// The roll-wide modifier, carried through so the annotation can show it.
    pub modifier: i32,
    /// The number that matters: kept dice with signs applied, plus the modifier.
    pub total: i32,
}

/// Roll the dice. Pure apart from the generator handed in — the same seed rolls the
/// same dice, which is what lets the tests pin the keep clause.
#[must_use]
pub fn roll(r: &Roll, rng: &mut Rng) -> Outcome {
    let mut terms = Vec::with_capacity(r.terms.len());
    let mut total = r.modifier;
    for t in &r.terms {
        let faces: Vec<u32> = (0..t.dice.count).map(|_| rng.die(t.dice.sides)).collect();
        let (kept, dropped) = apply_keep(&faces, t.dice.keep);
        let sign = if t.plus { 1i32 } else { -1 };
        total += sign * kept.iter().sum::<u32>() as i32;
        terms.push(TermRoll {
            faces,
            kept,
            dropped,
        });
    }
    Outcome {
        terms,
        modifier: r.modifier,
        total,
    }
}

/// Split the faces by the keep clause. Ties go to the earlier die — the dice fell in
/// some order and pretending otherwise would rewrite which one the player tapped.
fn apply_keep(faces: &[u32], keep: Option<Keep>) -> (Vec<u32>, Vec<u32>) {
    let Some(k) = keep else {
        return (faces.to_vec(), Vec::new());
    };
    let mut order: Vec<usize> = (0..faces.len()).collect();
    match k {
        Keep::Highest(_) => order.sort_by(|a, b| faces[*b].cmp(&faces[*a])),
        Keep::Lowest(_) => order.sort_by(|a, b| faces[*a].cmp(&faces[*b])),
    }
    let n = (k.count() as usize).min(faces.len());
    let keep_set: Vec<usize> = order[..n].to_vec();
    // Both groups keep the clause's own ordering: `kh` reads highest-first, `kl`
    // lowest-first, and the dropped dice follow the same direction.
    let kept = keep_set.iter().map(|i| faces[*i]).collect();
    let dropped = order[n..].iter().map(|i| faces[*i]).collect();
    (kept, dropped)
}

/// The written-back annotation for a roll: `→ 17 [12, +5]`.
///
/// Inside the brackets: the kept dice in term order, each carrying its term's sign —
/// so the printed numbers *sum to the total*, which is the honesty test for the whole
/// format — then the modifier with its sign, then a bar and the dropped dice after it.
/// The dropped dice sit past the bar because they are information, not arithmetic:
/// they are deliberately not in the sum.
#[must_use]
pub fn annotation(outcome: &Outcome, r: &Roll) -> String {
    let mut parts: Vec<String> = Vec::new();
    for (t, tr) in r.terms.iter().zip(&outcome.terms) {
        let sign = if t.plus { 1i32 } else { -1 };
        parts.extend(tr.kept.iter().map(|f| format!("{}", sign * *f as i32)));
    }
    if outcome.modifier != 0 {
        parts.push(format!("{:+}", outcome.modifier));
    }
    let dropped: Vec<String> = outcome
        .terms
        .iter()
        .flat_map(|t| t.dropped.iter().map(|d| d.to_string()))
        .collect();
    let body = if dropped.is_empty() {
        parts.join(", ")
    } else {
        format!("{} | {}", parts.join(", "), dropped.join(", "))
    };
    format!("{ARROW} {} [{body}]", outcome.total)
}

/// Split a roll line into the grammar and the written-back annotation, if it carries
/// one. The arrow is the seam; everything before it is the line as the author wrote it.
#[must_use]
pub fn split_annotation(text: &str) -> (&str, Option<&str>) {
    match text.find(ARROW) {
        Some(i) => (
            text[..i].trim_end(),
            Some(text[i + ARROW.len_utf8()..].trim()),
        ),
        None => (text.trim_end(), None),
    }
}

/// A read-back annotation: the total, and the dice text between the brackets exactly
/// as written (the `rolls` table stores that string; nobody re-formats it).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Annotation {
    /// The total the roll wrote.
    pub total: i32,
    /// The bracket contents — `12, +5` — as written.
    pub dice: String,
}

/// Read an annotation. A total with no well-formed brackets is no annotation at all:
/// the chip treats a malformed tail as an unrolled line rather than guessing a number
/// the file did not say.
#[must_use]
pub fn read_annotation(annotation: &str) -> Option<Annotation> {
    let (total, rest) = annotation.split_once(char::is_whitespace)?;
    let total = total.parse().ok()?;
    let rest = rest.trim();
    if !rest.starts_with('[') || !rest.ends_with(']') || rest.len() < 2 {
        return None;
    }
    Some(Annotation {
        total,
        dice: rest[1..rest.len() - 1].trim().to_string(),
    })
}

/// Rewrite a roll line with a fresh annotation — replacing the old one, never stacking
/// a second. This is the whole write-back: one line in, one line out.
#[must_use]
pub fn set_annotation(line: &str, r: &Roll, outcome: &Outcome) -> String {
    let (head, _) = split_annotation(line);
    format!("{head} {}", annotation(outcome, r))
}

/// The chip's one-line answer to "did it work": `hits AC 16`, `fails DC 15`,
/// `falls short of 15`. Meeting the number is enough — the same `≥` ruling the
/// probability chip uses, in the other surface's words.
#[must_use]
pub fn verdict(target: &Target, total: i32) -> String {
    let hit = total >= target.value;
    let verb = match (hit, target.word) {
        (true, TargetWord::Bare) => "meets",
        (true, _) => target.word.verb().unwrap_or("meets"),
        (false, _) => target.word.miss_verb(),
    };
    let name = target.word.name();
    if name.is_empty() {
        format!("{verb} {}", target.value)
    } else {
        format!("{verb} {name} {}", target.value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dice::parse::parse_roll;

    fn roll_of(text: &str) -> Roll {
        parse_roll(text).unwrap()
    }

    #[test]
    fn a_seeded_roll_is_the_same_roll_every_time() {
        let r = roll_of("2d8+1d6-2");
        let a = roll(&r, &mut Rng::seeded(7));
        let b = roll(&r, &mut Rng::seeded(7));
        assert_eq!(a, b);
    }

    #[test]
    fn the_keep_clause_keeps_the_highest_and_drops_the_rest() {
        let r = roll_of("4d6kh3");
        let o = roll(&r, &mut Rng::seeded(11));
        assert_eq!(o.terms[0].faces.len(), 4);
        let mut sorted = o.terms[0].faces.clone();
        sorted.sort_unstable();
        sorted.reverse();
        assert_eq!(
            o.terms[0].kept,
            &sorted[..3],
            "kept must be the three highest"
        );
        assert_eq!(o.terms[0].dropped, vec![sorted[3]]);
        assert_eq!(o.terms[0].kept, {
            // `kh` reads highest-first in the annotation.
            let mut k = o.terms[0].kept.clone();
            k.sort_unstable();
            k.reverse();
            k
        });
        assert_eq!(o.total, sorted[..3].iter().sum::<u32>() as i32);
    }

    #[test]
    fn the_annotation_is_the_brainstorm_shape() {
        let r = roll_of("1d20+5");
        let o = Outcome {
            terms: vec![TermRoll {
                faces: vec![12],
                kept: vec![12],
                dropped: vec![],
            }],
            modifier: 5,
            total: 17,
        };
        assert_eq!(annotation(&o, &r), "→ 17 [12, +5]");
    }

    #[test]
    fn dropped_dice_sit_past_the_bar_and_out_of_the_sum() {
        let r = roll_of("4d6kh3+3");
        let o = Outcome {
            terms: vec![TermRoll {
                faces: vec![5, 6, 4, 1],
                kept: vec![6, 5, 4],
                dropped: vec![1],
            }],
            modifier: 3,
            total: 18,
        };
        assert_eq!(annotation(&o, &r), "→ 18 [6, 5, 4, +3 | 1]");
    }

    #[test]
    fn a_subtracted_term_shows_its_dice_negated_so_the_printed_numbers_sum_to_the_total() {
        let r = roll_of("2d8-1d6");
        let o = roll(&r, &mut Rng::seeded(3));
        let text = annotation(&o, &r);
        let shown: i32 = read_annotation(text.split(ARROW).nth(1).unwrap().trim())
            .unwrap()
            .dice
            .split(',')
            .map(|p| p.trim().parse::<i32>().unwrap())
            .sum();
        assert_eq!(shown, o.total, "annotation {text}");
    }

    #[test]
    fn set_annotation_replaces_rather_than_stacks() {
        let r = roll_of("1d20+5");
        let first = set_annotation("!r 1d20+5", &r, &outcome(17, &[12], 5));
        assert_eq!(first, "!r 1d20+5 → 17 [12, +5]");
        let second = set_annotation(&first, &r, &outcome(9, &[4], 5));
        assert_eq!(second, "!r 1d20+5 → 9 [4, +5]");
        assert_eq!(second.matches(ARROW).count(), 1);
    }

    fn outcome(total: i32, kept: &[u32], modifier: i32) -> Outcome {
        Outcome {
            terms: vec![TermRoll {
                faces: kept.to_vec(),
                kept: kept.to_vec(),
                dropped: vec![],
            }],
            modifier,
            total,
        }
    }

    #[test]
    fn split_and_read_round_trip_a_written_line() {
        let (head, ann) = split_annotation("!r 1d20+5 vs AC16 (Thane) → 17 [12, +5]");
        assert_eq!(head, "!r 1d20+5 vs AC16 (Thane)");
        let a = read_annotation(ann.unwrap()).unwrap();
        assert_eq!(a.total, 17);
        assert_eq!(a.dice, "12, +5");
    }

    #[test]
    fn a_malformed_tail_is_no_annotation_at_all() {
        assert_eq!(read_annotation("17"), None);
        assert_eq!(read_annotation("17 [12, +5"), None);
        assert_eq!(read_annotation("seventeen [12]"), None);
    }

    #[test]
    fn the_verdict_says_which_way_it_went_in_the_target_s_own_words() {
        let r = roll_of("1d20+5 vs AC16");
        let ac = r.target.unwrap();
        assert_eq!(verdict(&ac, 17), "hits AC 16");
        assert_eq!(verdict(&ac, 16), "hits AC 16"); // meeting it counts
        assert_eq!(verdict(&ac, 15), "misses AC 16");
        let dc = roll_of("1d20 vs DC15").target.unwrap();
        assert_eq!(verdict(&dc, 14), "fails DC 15");
        let bare = roll_of("1d20 vs 15").target.unwrap();
        assert_eq!(verdict(&bare, 15), "meets 15");
        assert_eq!(verdict(&bare, 14), "falls short of 15");
    }

    #[test]
    fn the_grammar_grows_the_forms_the_brainstorm_reserved() {
        // Percentile.
        let r = roll_of("1d% vs 30");
        assert_eq!(r.terms[0].dice.sides, 100);
        // Multi-term with a roll-wide modifier: the -2 belongs to the roll, and a
        // trailing number on a *subtracted* term must not flip its sign.
        let r = roll_of("2d8-1d6-2");
        assert_eq!(r.terms.len(), 2);
        assert!(!r.terms[1].plus);
        assert_eq!(r.modifier, -2);
        // Attribution.
        let r = roll_of("1d20+5 vs DC15 (Thane)");
        assert_eq!(r.label.as_deref(), Some("Thane"));
        // A bare second term is refused, not guessed into a sum.
        assert!(parse_roll("2d8 1d6").is_err());
        // `!r` asks for a roll; `!ready` is a word.
        assert_eq!(crate::dice::parse::roll_request("!r 1d20"), Some("1d20"));
        assert_eq!(crate::dice::parse::roll_request("!ready 1d20"), None);
    }
}
