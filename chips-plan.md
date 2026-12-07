# Session-linked chips: the cue and the counter (P7.10)

Written 2026-12-06, before any of it is built, because the rulings exist (brainstorm
"Session-linked chips and relative queries", ruled 2026-11-08, GM round 3; roadmap
P7.10) and the plan does not. The `relative: current` half of that ruling **shipped
with P4.3 M5** (2026-11-10) — the anchor path is already in the embed cache key. What
is left, and what this plan covers, is the two callout kinds.

## What this is, in one line

Two callout kinds that ride the built callout machinery and grow a **clickable chip**:
`> [!cue] The Apotheosis` names a track and shows the section it belongs to (click
copies the name), and `> [!counter] Unmaking clock` with a `4 / 5` body line grows a
bar painted from those numbers (click ticks them, in place, as plain text).

## The policy it lives under (already ruled, not re-litigated here)

- The app **never plays anything and never interrupts**: no notification, no
  scroll-triggered anything, no media surface. The GM screen is the notification.
- The counter's numbers **stay plain text in the buffer**; the bar is paint.
- A click **edits the byte ranges the chip painted** — the paint record carries its
  own identity, the `HitLine`/`PhantomHit` discipline. Never a text search, never
  "the Nth counter in the note".
- **One counter per callout block**; a body with two `n / m` lines paints no bar and
  offers no click — no affordance beats a wrong affordance.
- Inside an embed the edit goes to the **embedded note's buffer**; the transitive
  dirty dot and `:w` fan-out follow the existing `touched` bookkeeping.
- Tests assert **which** counter changed, never "a count went up".
- The GM screen **embeds** counter blocks; a counter is never a query cell with
  write-back (refused: a second source of truth).

## Rulings taken for this milestone (2026-12-06)

The brainstorm settles the shape; these fill the gaps it left, each following the
ruling of record. A different answer to any of them is a small change.

| # | question | ruling (assumption shipped on) |
| --- | --- | --- |
| A | what counts as a counter body line | a body row that **trims to exactly `n / m`** (non-negative integers, spaces around `/` optional). Prose around the numbers is prose, not a counter. |
| B | what a tick does at the cap | click increments by one and **stops at `m`** — past full the bar would lie. No decrement gesture: winding a counter back is editing the text, which is always available. **Superseded 2026-12-07 (user ask):** right-click winds back by one and **stops at `0`** — the right button did nothing anywhere in the app, so the gesture was free. The cap rule stands: both ends refuse in words, never silence. |
| C | how the bar is drawn | **quads, not glyphs**, after the `n / m` row: `min(m, 12)` cells, filled = round(n/m × cells). A block glyph that the font does not hold is a tofu box; two quads cannot fail that way. |
| D | the cue's chip text | `→ <heading>` after the header row, in the cue's accent. `→` is the glyph the app already speaks (`:roll` answers with it). Unanchored cue → **no chip**; a dead `for: ^ref` → unanchored. |
| E | the `for:` override spelling | a body row `for: ^ref` inside the cue callout. The title stays the track name whole. |
| F | a cue with no title | no copy affordance — there is no track name to copy. The anchor chip still shows. |
| G | what copy hands over | the header's title bytes, trimmed, raw — the title is plain text, not markdown to resolve. **Superseded 2026-12-07 (G′, user ask):** the callout's **body** when it has one — the GM parks a song link inside the box and clicks it out — and the title otherwise. `for: ^ref` rows are machinery and never the payload. The receipt names the cue by title (or the payload's first line when there is no title). |
| H | the copy's receipt | the status line (`copied The Apotheosis`). The ruling's "never in the status bar" governs the cue's **hint** surface; a receipt for a click the hand made is the app's existing language (`:yank` says). |
| I | does a chip click move the caret | **no** — the click is consumed, the caret stays. The fold marker set the precedent: the gesture is about the chip, not about where to type. |
| J | colours and marks | `cue` wears the `tag` colour with a new gutter mark (a flag); `counter` wears `callout_warning` with a new mark (a clock). Same-colour pairs keep distinct marks, as `marks` demands. |

## The grammar

A callout is a cue/counter by its header name (`from_name`): `[!cue]`, `[!counter]`.
The **body** is the callout's rows after the header row, fence-aware: a fenced block
inside the body is code, and a `4 / 5` inside it is a snippet line, not a counter.

- **Counter**: scan the body for rows that trim to `n / m`. Exactly one → the chip,
  carrying the byte range of `n` in the note the row belongs to. Zero → no bar, no
  click. Two or more → no bar, no click (the ambiguity rule).
- **Cue**: the chip's anchor is the **nearest heading above the header row** (fence-
  aware), computed at scan time and displayed beside the chip — nothing is stored, so
  moving the chip moves its meaning. A body row `for: ^ref` overrides: the anchor is
  the nearest heading above the block that id names (P4.9's block map); a ref the note
  does not hold is unanchored.

## Edge ledger

- **EDGE-C1** — the counter's byte range belongs to the exact text the scan read. A
  tick re-scans before the next tick; a range is never reused across an edit.
- **EDGE-C2** — two `n / m` rows in one callout: no bar, no click, on either row.
- **EDGE-C3** — `n > m` as authored (6/5): the bar paints full, the click is a no-op,
  and the numbers stay exactly as written. The numbers are the truth; the bar is paint.
- **EDGE-C4** — `m = 0`: the bar paints empty and the click is a no-op. No division
  by zero anywhere in the bar's arithmetic.
- **EDGE-C5** — a tick is **one undo group** and skips the vim `.` register: one `u`
  returns the number; `.` never replays a dead tick.
- **EDGE-C6** — a folded callout (`[!counter]-`) hides its body rows, so the bar has
  no display row to stand on and no click exists until the fold opens. The header's
  gutter mark still says what the box is.
- **EDGE-C7** — a cue before any heading renders unanchored: no chip, nothing invented.
- **EDGE-C8** — a `for: ^ref` naming no block is unanchored, same as C7.
- **EDGE-C9** — the chip is paint: `:raw` shows the source rows and the chip rides
  them, exactly as the dice readout does; the file never gains a byte from a chip.
- **EDGE-C10** — focus mode dims the chip with its row; a dimmed bar is a faded bar,
  not a hidden one.
- **EDGE-C11** — a counter row inside a **view** embed carries the origin of the note
  that owns the row (an embed body's rows can belong to different notes); the click
  edits that note's buffer through the window's registry, and a dirty embed with no
  tab materialises one — the P4.0b rule, not a new one.
- **EDGE-C12** — a counter inside the **entered** block edits the buffer the block is
  being typed into; the caret and selection are untouched by the tick.
- **EDGE-C13** — two windows on one vault reach each other through `apply_disk_
  changes`, which re-reads a clean buffer and leaves a dirty one alone. Known-and-
  honest from the ruling; no new work.
- **EDGE-C14** — an agent write lands in the buffer, the change id moves, and the
  chip re-answers from the new text the same frame.

## Milestones

**M1 — core.** `CalloutKind::Cue`/`Counter` (`from_name`, accents, the contrast walk),
and `shale_core::chips`: the fence-aware callout-body scan for counters (with the
`n` byte range) and the cue's anchor derivation (heading-above, `for: ^ref` override
through the block map). Pure Rust, no gpui. Tests: the ambiguity rule, the fence
rule, the range contract (re-scan per step), the override resolution.

**M2 — the paint, host rows.** The two gutter marks (flag, clock) in `line::marks`;
the counter bar and the cue chip painted after their rows through the existing chip
machinery (`chip_after`, the room rule); `HitLine` records what was painted **and
where**, with the click payload riding the record. Tests read the paint.

**M3 — the click, host rows.** `on_click` asks the chip record before the caret;
the tick splices the `n` range in one undo group skipping `.`; the copy writes the
clipboard and the workspace says the receipt. Tests: two counters `4/5` and `4/9`,
tick the second, the first is byte-identical (the ruling's own test); one `u`; `.`
after a tick; the cap; the copy payload.

**M4 — embeds.** The chip computed from the embedded buffer for the entered block,
and carried on the `PhantomLine` for view blocks, with the `PhantomHit` recording the
chip's band and payload ahead of the enter-the-embed answer. The edit goes through
the registry; the materialise-the-tab rule rides. Tests: tick from a view embed
lights the source tab's dirty dot and leaves the host's bytes alone; tick inside the
entered block.

**M5 — close.** `docs/notes.md` (the callout section gains the two kinds and the
clicks), the roadmap item closed with the assumptions named, the falsification
battery, the Windows gate.

## Landing (2026-12-06)

All five milestones shipped: M1 `5c949d3`, M2+M3 `ed28382`, M4 `4d10418`, M5 with
the roadmap close. The battery (`scripts/falsify_battery.py`) pinned 12/12 and
caught two fixture faults: the caret-stays test compared buffer text instead of
the caret (`caret_text` is the whole buffer), and the phantom band's x-range rule
had no witness that clicked the row *outside* the band —
`a_click_on_an_embedded_row_outside_the_band_enters_instead` is that witness.
Two rulings rode the landing unchanged; one shipped slightly wider than planned,
named here: the plan keyed the chip to the row's end byte, and the scan's
`row_end` is the **trimmed** end, so a counter row with trailing whitespace gets
no chip — conservative, and the same shape as the dice key. The Windows gate was
the cross-compile (`--all-targets`, clean); the wine runtime run was skipped —
no platform surface in this feature.

## What is deliberately not here

- `:cues` and the copy-tonight's-counters command — the ruling makes tonight's cues
  a **relative query on the GM screen**; an explicit command is a door over that
  query, not new machinery, and no item owns it yet.
- Scene cards — a relative query whose rows are notes, embedded. Zero machinery.
- The GM cockpit — a named workspace (P3.7).
- Playback, media, "now playing", scroll-triggered anything — refused in the ruling.
- Decrement gestures, counter write-back as a query cell — refused.
