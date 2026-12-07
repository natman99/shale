//! The cue and counter chips (roadmap P7.10): what the callout machinery already
//! knows, read one level up.
//!
//! A `> [!cue] The Apotheosis` names a track, and the app shows *where it belongs* —
//! the section the cue sits in, derived at scan time and never stored, so moving the
//! chip moves its meaning and there is nothing to keep in sync. A
//! `> [!counter] Unmaking clock` with a `4 / 5` body line grows a bar painted from
//! those numbers, which stay plain text in the buffer.
//!
//! This module answers both questions about a text and nothing else: no window, no
//! buffer, no cache. The app caches the answers against the buffer's change id the
//! same way it caches the dice readouts, and every byte range handed back belongs to
//! the exact text that was scanned — a caller that edits the text re-scans before
//! asking again (chips-plan EDGE-C1).
//!
//! The callout walk follows [`crate::mdstyle`] exactly: a callout opens on a quote
//! line whose content parses as a callout header and runs until the first line that
//! is not a blockquote line. A fence inside a callout body is body text here for the
//! same reason it is body text to the styler — the fence scan reads the line's start,
//! and a `>` starts a quote, not a fence — so the two scans can never disagree about
//! which rows are the box's.

use crate::mdstyle::CalloutKind;
use crate::mdstyle::object::{HeadingLine, heading_lines};
use crate::mdstyle::{
    block_map, callout_header, quote_content_start, valid_block_id, without_block_anchor,
};

/// A counter callout's number row, as the scan found it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CounterChip {
    /// The box's title, trimmed — the counter's name, for the receipt a tick says.
    pub title: Option<String>,
    /// The value as written.
    pub value: i64,
    /// The maximum as written. `0` paints an empty bar and ticks nowhere (EDGE-C4).
    pub max: i64,
    /// The byte range of the value's digits in the scanned text. A tick splices
    /// exactly this range; it is valid only against the text that was scanned.
    pub value_range: (usize, usize),
    /// The byte offset of the end of the counter's row, newline excluded — the key
    /// the render pass matches a chip to its row, the same key the dice readout uses.
    pub row_end: usize,
}

/// A cue callout's header row, as the scan found it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CueChip {
    /// The track name: the header's custom title, trimmed. `None` when the header
    /// carries no title — there is nothing to copy unless the body spells something
    /// to copy (chips-plan ruling F, widened 2026-12-07 by ruling G′).
    pub title: Option<String>,
    /// What the click puts on the clipboard (ruling G′, 2026-12-07): the callout's
    /// body text when it has any — so the GM can park a song link inside the box —
    /// with `for: ^ref` override rows excluded, since they are machinery and not
    /// content. Falls back to the title when the body is empty, which is the
    /// original ruling G payload. `None` when neither has anything.
    pub copy: Option<String>,
    /// The section the cue belongs to: the nearest enclosing heading's text, or
    /// `None` when the cue sits before any heading, or a `for: ^ref` override names
    /// no block. Nothing is invented for an unanchored cue (EDGE-C7/C8).
    pub anchor: Option<String>,
    /// The byte offset of the end of the header row, newline excluded.
    pub row_end: usize,
}

/// One body row of an open callout, in the scanned text's byte coordinates.
struct BodyRow {
    /// First non-blank byte after the `>` markers.
    start: usize,
    /// One past the last non-blank byte of the row.
    end: usize,
    /// The row's end (last non-blank byte + 1) — the render-pass key.
    row_end: usize,
}

/// A callout the walk found, with its body rows.
struct FoundCallout {
    kind: CalloutKind,
    /// 0-based line of the header row.
    header_line: usize,
    header_row_end: usize,
    title: Option<String>,
    body: Vec<BodyRow>,
}

/// Every cue or counter callout in the text, in order, with its body rows.
///
/// The walk is `scan_line`'s: a line that does not start (after indentation) with
/// `>` closes an open callout; a quote line continues it; only a line that opens a
/// callout parses as a header.
fn callouts(text: &str) -> Vec<FoundCallout> {
    let mut out: Vec<FoundCallout> = Vec::new();
    let mut open: Option<FoundCallout> = None;
    let mut line_start = 0usize;
    for (line_index, raw) in text.split_inclusive('\n').enumerate() {
        let content_len = raw.trim_end_matches(['\n', '\r']).len();
        let content = &raw[..content_len];
        let line_end = line_start + content_len;
        if content.trim_start().starts_with('>') {
            let qs = quote_content_start(content);
            let rest = &content[qs..];
            if let Some(callout) = open.as_mut() {
                // A quote line inside an open box is a body row — including one that
                // would itself parse as a header, exactly as `scan_line` decides.
                let lead = rest.len() - rest.trim_start().len();
                let start = line_start + qs + lead;
                let trimmed_len = rest.trim_end().len().saturating_sub(lead);
                let end = (start + trimmed_len).max(start).min(line_end);
                callout.body.push(BodyRow {
                    start,
                    end,
                    row_end: end,
                });
            } else if let Some((kind, _name_end, _header_end, title_start)) = callout_header(rest) {
                let title = rest[title_start..].trim();
                open = Some(FoundCallout {
                    kind,
                    header_line: line_index,
                    header_row_end: line_end,
                    title: (!title.is_empty()).then(|| title.to_string()),
                    body: Vec::new(),
                });
            }
        } else if let Some(callout) = open.take() {
            out.push(callout);
        }
        line_start = line_end + 1;
    }
    if let Some(callout) = open.take() {
        out.push(callout);
    }
    out
}

/// The `n / m` row grammar: the row's trimmed content is a run of digits, optional
/// spaces, one `/`, optional spaces, and a run of digits — nothing else (chips-plan
/// ruling A: prose around the numbers is prose). Returns the two values and the
/// byte range of the value's digits within `trimmed`. `pub` so the app can
/// re-check a painted chip against the current text before splicing it (EDGE-C1) —
/// the same grammar the scan used, not a second one.
pub fn counter_line(trimmed: &str) -> Option<(i64, std::ops::Range<usize>, i64)> {
    let slash = trimmed.find('/')?;
    let left = trimmed[..slash].trim_end();
    let right = trimmed[slash + 1..].trim_start();
    if left.is_empty()
        || right.is_empty()
        || !left.bytes().all(|b| b.is_ascii_digit())
        || !right.bytes().all(|b| b.is_ascii_digit())
    {
        return None;
    }
    // `trimmed` has no leading or trailing blanks, so the value starts at 0 and the
    // maximum ends at the row's end; everything between them must be the slash and
    // blanks alone.
    let between = &trimmed[left.len()..trimmed.len() - right.len()];
    if between.chars().any(|c| !c.is_whitespace() && c != '/') || !between.contains('/') {
        return None;
    }
    let value = left.parse().ok()?;
    let max = right.parse().ok()?;
    Some((value, 0..left.len(), max))
}

/// The `for: ^ref` override row (chips-plan ruling E): the first body row that
/// spells it, and the block id it names.
fn for_override<'a>(text: &'a str, body: &'a [BodyRow]) -> Option<&'a str> {
    body.iter().find_map(|row| {
        let content = &text[row.start..row.end];
        let rest = content.strip_prefix("for:")?.trim_start();
        let id = rest.strip_prefix('^')?;
        valid_block_id(id).then_some(id)
    })
}

/// The heading text a cue chip would show for the heading nearest above `line`
/// (strictly above), or above the block an override names (at or above its first
/// line, so a block that *is* a heading names its own section). A heading with no
/// text — a bare `#` — names nothing to show, and reads as unanchored.
fn anchor_text(
    text: &str,
    headings: &[HeadingLine],
    line: usize,
    inclusive: bool,
) -> Option<String> {
    let head = headings.iter().rev().find(|h| {
        if inclusive {
            h.line <= line
        } else {
            h.line < line
        }
    })?;
    let raw = text[head.text_start..head.text_end].trim();
    let name = without_block_anchor(raw).trim();
    (!name.is_empty()).then(|| name.to_string())
}

/// Every counter chip in the text, in order.
///
/// One counter per callout block: a body with exactly one `n / m` row grows a chip;
/// a body with none has nothing to paint, and a body with two or more is ambiguous,
/// which paints no bar and offers no click on either row (EDGE-C2 — no affordance
/// beats a wrong affordance).
pub fn counters(text: &str) -> Vec<CounterChip> {
    callouts(text)
        .into_iter()
        .filter(|c| c.kind == CalloutKind::Counter)
        .filter_map(|c| {
            let found: Vec<_> = c
                .body
                .iter()
                .filter_map(|row| {
                    let trimmed = &text[row.start..row.end];
                    counter_line(trimmed).map(|(value, digits, max)| (row, value, digits, max))
                })
                .collect();
            let &(row, value, ref digits, max) = match found.as_slice() {
                [one] => one,
                _ => return None,
            };
            Some(CounterChip {
                title: c.title,
                value,
                max,
                value_range: (row.start + digits.start, row.start + digits.end),
                row_end: row.row_end,
            })
        })
        .collect()
}

/// Every cue chip in the text, in order.
///
/// The anchor is the nearest enclosing heading, derived here and displayed beside
/// the chip — never stored, so moving the chip moves its meaning. A body row
/// `for: ^ref` overrides the derivation: the anchor is the heading enclosing the
/// block that id names, which survives a heading rename because the ref does
/// (P4.9's block map is the resolver).
pub fn cues(text: &str) -> Vec<CueChip> {
    let found = callouts(text)
        .into_iter()
        .filter(|c| c.kind == CalloutKind::Cue)
        .collect::<Vec<_>>();
    if found.is_empty() {
        return Vec::new();
    }
    let headings = heading_lines(text);
    found
        .into_iter()
        .map(|c| {
            let anchor = match for_override(text, &c.body) {
                Some(id) => {
                    let map = block_map(text);
                    map.anchors
                        .iter()
                        .find(|a| a.id == id)
                        .and_then(|a| map.blocks.get(a.block))
                        .and_then(|b| anchor_text(text, &headings, b.first_line, true))
                }
                None => anchor_text(text, &headings, c.header_line, false),
            };
            // The copy payload (ruling G′): the body when it says anything, with
            // the `for: ^ref` override rows excluded — they anchor the chip, they
            // are not what the GM meant to carry out of the note. No body, no
            // payload but the title, which is the original ruling G.
            let body: Vec<&str> = c
                .body
                .iter()
                .filter(|row| {
                    let content = &text[row.start..row.end];
                    !content.trim_start().starts_with("for:")
                })
                .map(|row| text[row.start..row.end].trim())
                .filter(|line| !line.is_empty())
                .collect();
            let copy = if body.is_empty() {
                c.title.clone()
            } else {
                Some(body.join("\n"))
            };
            CueChip {
                title: c.title,
                copy,
                anchor,
                row_end: c.header_row_end,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_two_kinds_parse_from_their_names() {
        assert_eq!(CalloutKind::from_name("cue"), CalloutKind::Cue);
        assert_eq!(CalloutKind::from_name("CUE"), CalloutKind::Cue);
        assert_eq!(CalloutKind::from_name("counter"), CalloutKind::Counter);
        // No aliases were ruled: `music` stays a box of a type the app does not know.
        assert_eq!(CalloutKind::from_name("music"), CalloutKind::Other);
    }

    #[test]
    fn a_counter_row_grows_a_chip_carrying_its_own_range() {
        let text = "# Act II\n\n> [!counter] Unmaking clock\n> 4 / 5\n";
        let chips = counters(text);
        assert_eq!(chips.len(), 1);
        let chip = &chips[0];
        assert_eq!((chip.value, chip.max), (4, 5));
        // EDGE-C1: the range belongs to the scanned text — slice it back and read it.
        assert_eq!(&text[chip.value_range.0..chip.value_range.1], "4");
        // The key is the end of the `4 / 5` row.
        assert_eq!(
            &text[..chip.row_end],
            "# Act II\n\n> [!counter] Unmaking clock\n> 4 / 5"
        );
    }

    #[test]
    fn the_slash_needs_no_spaces_but_tolerates_them() {
        for spelling in ["4/5", "4 /5", "4/ 5", "4  /  5"] {
            let text = format!("> [!counter] clock\n> {spelling}\n");
            let chips = counters(&text);
            assert_eq!(chips.len(), 1, "{spelling} must parse");
            assert_eq!((chips[0].value, chips[0].max), (4, 5), "{spelling}");
        }
    }

    #[test]
    fn prose_around_the_numbers_is_prose() {
        let text = "> [!counter] clock\n> the clock reads 4 / 5 now\n";
        assert!(counters(text).is_empty());
    }

    #[test]
    fn two_number_rows_are_ambiguous_and_neither_gets_an_affordance() {
        // EDGE-C2, the ruling's own posture: no bar, no click, on either row.
        let text = "> [!counter] clock\n> 4 / 5\n> 2 / 9\n";
        assert!(counters(text).is_empty());
    }

    #[test]
    fn the_header_title_is_not_a_number_row() {
        let text = "> [!counter] 4 / 5\n";
        assert!(counters(text).is_empty());
    }

    #[test]
    fn numbers_outside_a_counter_box_are_ordinary_text() {
        let text = "4 / 5\n\n> [!note] a note\n> 4 / 5\n";
        assert!(counters(text).is_empty());
    }

    #[test]
    fn two_counter_boxes_grow_two_chips() {
        let text = "> [!counter] clock\n> 4 / 5\n\nplain\n\n> [!counter] doom\n> 2 / 9\n";
        let chips = counters(text);
        assert_eq!(chips.len(), 2);
        assert_eq!((chips[0].value, chips[0].max), (4, 5));
        assert_eq!((chips[1].value, chips[1].max), (2, 9));
    }

    #[test]
    fn a_fold_marker_on_the_header_still_opens_the_box() {
        let text = "> [!counter]- clock\n> 4 / 5\n";
        assert_eq!(counters(text).len(), 1);
    }

    #[test]
    fn a_number_too_big_for_the_machine_is_not_a_counter() {
        // Honest refusal, not a wrong chip: the parse fails and the row is a row.
        let text = "> [!counter] clock\n> 99999999999999999999999 / 5\n";
        assert!(counters(text).is_empty());
    }

    #[test]
    fn a_blank_line_closes_the_box_where_the_styler_closes_it() {
        let text = "> [!counter] clock\n\n> 4 / 5\n";
        // The `4 / 5` row is an ordinary quote line, not the counter's body.
        assert!(counters(text).is_empty());
    }

    #[test]
    fn a_cue_reads_the_section_it_stands_in() {
        let text = "# Setup\n\n## The Fall\n\n> [!cue] The Apotheosis\n";
        let chips = cues(text);
        assert_eq!(chips.len(), 1);
        assert_eq!(chips[0].title.as_deref(), Some("The Apotheosis"));
        assert_eq!(chips[0].anchor.as_deref(), Some("The Fall"));
    }

    #[test]
    fn a_cue_before_any_heading_is_unanchored_and_invents_nothing() {
        // EDGE-C7.
        let text = "> [!cue] Overture\n\n# Act I\n";
        let chips = cues(text);
        assert_eq!(chips.len(), 1);
        assert_eq!(chips[0].anchor, None);
    }

    #[test]
    fn a_hash_in_a_fence_is_not_a_section() {
        let text = "```\n# not a heading\n```\n\n> [!cue] After the fence\n";
        assert_eq!(cues(text)[0].anchor, None);
    }

    #[test]
    fn a_heading_inside_a_quote_is_quoting_not_sectioning() {
        let text = "> # quoted heading\n\n> [!cue] After the quote\n";
        assert_eq!(cues(text)[0].anchor, None);
    }

    #[test]
    fn the_for_override_anchors_to_the_named_block_and_survives_a_rename() {
        let text = "# One\n\npara ^the-block\n\n# Two\n\n> [!cue] Track\n> for: ^the-block\n";
        let chips = cues(text);
        assert_eq!(chips[0].anchor.as_deref(), Some("One"));
        // The heading renamed; the ref did not move, and neither does the anchor.
        let renamed = text.replace("# One", "# One, retitled");
        assert_eq!(cues(&renamed)[0].anchor.as_deref(), Some("One, retitled"));
    }

    #[test]
    fn a_dead_for_ref_is_unanchored() {
        // EDGE-C8.
        let text = "# One\n\n> [!cue] Track\n> for: ^no-such-block\n";
        assert_eq!(cues(text)[0].anchor, None);
    }

    #[test]
    fn a_cue_without_a_title_has_nothing_to_copy() {
        // Ruling F: no title and no body is the app's signal to offer no copy.
        let text = "# One\n\n> [!cue]\n";
        let chips = cues(text);
        assert_eq!(chips[0].title, None);
        assert_eq!(chips[0].copy, None);
        assert_eq!(chips[0].anchor.as_deref(), Some("One"));
    }

    #[test]
    fn the_copy_is_the_body_when_the_body_says_something() {
        // Ruling G′ (2026-12-07): the GM parks the song link inside the box, and
        // the click carries the link out — not the title.
        let text = "# One\n\n> [!cue] The Apotheosis\n> https://music.youtube.com/watch?v=x\n";
        let chips = cues(text);
        assert_eq!(
            chips[0].copy.as_deref(),
            Some("https://music.youtube.com/watch?v=x")
        );
    }

    #[test]
    fn the_copy_falls_back_to_the_title_when_the_body_is_empty() {
        // The original ruling G payload, kept for title-only cues.
        let text = "# One\n\n> [!cue] The Apotheosis\n";
        assert_eq!(cues(text)[0].copy.as_deref(), Some("The Apotheosis"));
    }

    #[test]
    fn a_for_row_is_machinery_and_never_the_copy() {
        // The override row anchors the chip; it is not content to carry out.
        let text = "# One\n\npara ^b\n\n> [!cue] Track\n> for: ^b\n";
        assert_eq!(cues(text)[0].copy.as_deref(), Some("Track"));
    }

    #[test]
    fn a_body_of_several_rows_copies_joined_and_trimmed() {
        let text = "# One\n\n> [!cue] Track\n>  https://example.one \n> https://example.two\n";
        assert_eq!(
            cues(text)[0].copy.as_deref(),
            Some("https://example.one\nhttps://example.two")
        );
    }

    #[test]
    fn a_for_row_is_not_a_counter_and_a_number_in_a_cue_is_not_either() {
        let text = "# One\n\n> [!cue] Track\n> for: ^x\n> 4 / 5\n";
        assert!(counters(text).is_empty());
        assert_eq!(cues(text).len(), 1);
    }

    #[test]
    fn a_heading_carrying_its_own_id_anchors_without_the_id() {
        let text = "## The Fall ^fall\n\n> [!cue] Descent\n";
        assert_eq!(cues(text)[0].anchor.as_deref(), Some("The Fall"));
    }

    #[test]
    fn a_nested_quote_row_still_counts_as_the_box_body() {
        let text = "> [!counter] clock\n> > 4 / 5\n";
        assert_eq!(counters(text).len(), 1);
    }
}
