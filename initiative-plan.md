# P7.1 — the initiative tracker (plan)

The ruled shape is in `brainstorm.md` ("Initiative tracker ✅") and the one-special-table
parent rule; `references/gm-toolkit-rulings.md` carries the binding rulings for the GM
cluster. This file is the implementation record: what the ruled words mean in bytes, the
edge ledger, and the milestone order.

## The shape, in one paragraph

An initiative table is a plain markdown table in the session note. The **table is the
state**: the turn lives in the table as a marker character, the round lives in the note's
frontmatter as a number, and every verb is a plain text edit — dirty, autosaved, undone by
one `u`, logged with provenance like any other edit. The mode adds three things and nothing
else: a keymap context on those rows, an active-row marker the keys move, and renderer
paint that says whose turn it is. No new surface, no panel, no database table, no clock of
the app's own.

## Rulings (binding)

1. **Which table earns the mode.** A table is an initiative table when its **header row
   holds a cell that reads `Init` or `Initiative`** (trimmed, case-insensitive). That is
   the whole test. A table without it is a plain table: no context, no paint, no verbs —
   the one-special-table rule answered by the header, not by a config key or a frontmatter
   declaration.
2. **Turn order is row order.** The mode never sorts on its own, never re-reads the `Init`
   column to decide who is next. The GM ordered the rows; `]t` walks them top to bottom and
   wraps. Sorting a table unasked is the parent rule's "advances the table" case.
   **Amended by ruling 11 (2026-12-01):** the GM may ask for the order once, with `:sort`.
3. **The turn marker is a `>` at the start of the active row's first cell.** `| >3 | Thane
   | 18 | 34/40 | |`. It is text, so `:raw` shows it, an agent can read it, and `u` takes it
   back. One marker per table: moving the turn clears every marker in the table and writes
   one. A table with no marker has no turn; `]t` puts one on the first body row.
4. **The round is the note's `round:` property.** A number in the frontmatter block, written
   by `:round`, indexed as a `props` row, painted in the table's header row. The ruled text
   says "round counter in the table header" — that is the *paint*; the storage home is the
   prop, because the brainstorm's own synergy line asks `.shq` to answer "average rounds per
   fight", and a counter that lives nowhere queryable cannot answer it. The GM toolkit
   already keeps spine numbers as props (`session:`, `campaign:`), so this is the same
   vocabulary.
5. **The verbs act on the active row, not the caret row.** `:damage 14`, `:heal 8`,
   `:condition restrained 2` and `:inspect` all read the marker. The caret decides *which
   table* is in hand (the table it stands in), which is what turns the context on.
6. **HP is `n` or `n/m`.** `:damage` subtracts and may go below zero (2014: damage past 0
   is real); `:heal` adds and caps at `m` when the cell carries one. A cell that is neither
   shape is refused by name — the verb never guesses a number out of prose.
7. **Conditions are comma-separated `name [N]` entries.** `:condition restrained 2` sets or
   replaces that entry; `:condition restrained` (no number) clears it. A number ticks down
   by one when the turn *leaves* the row (`]t`/`[t`), and the entry is removed at zero. An
   entry the grammar cannot read is left exactly as written — no affordance beats a wrong
   one, and the tick says which entry it skipped.
8. **`:inspect` writes one `![[<combatant>#statblock]]` line directly under the table.**
   Ruled in `brainstorm.md`: rewritten rather than stacked, never inside a cell, plain text
   the reader can see in `:raw` and undo. Its identity is positional: the line immediately
   below the table's last row.
9. **A verb is one undo group and skips the vim `.` register.** `]t` that ticks a condition
   is two edits and one `u`. Damage, heal and condition are events with numbers in them —
   replaying one with `.` would apply the same number to whatever row the caret has moved
   to. Same posture as a dice roll (`editor/actions.rs::roll_at_caret`).
10. **The paint is a left bar in `accent` on the active row, dimmed rows at `HP <= 0`, and
    the round in the header row.** All render-only; the source stays a normal table. No new
    palette role in this round (open question Q1).
11. **MCP needs no new machinery.** The state is plain text in the note, so `read_note`
    already answers "what's the table, whose turn, what round". The agent acts through the
    pending-edit review path (P2.5), which is the only door an agent has for changing a
    window's buffer. M4 proves that with tests and says so in the docs; it builds no tool.

11. **`:sort` generates the order on request (ruled 2026-12-01).** The GM's words: the
    point of the system is to escape "the tedium of sorting a list over and over", and the
    sort must reorder the rows, not just number them. So `:sort` puts the body rows in
    `Init` order — highest first, ties left in the order the GM wrote them — and writes
    each row's place into the `Pos` column. It is one verb the GM asks for, never a thing
    that happens on its own: the manual-tables rule refuses a table whose order is kept up
    to date by not having to update it, and this is the GM updating it with one keystroke
    instead of five. One undo group, so `u` puts the GM's own order back. A row whose
    `Init` cell is not an integer refuses the whole sort and names every row that needs a
    number: parking `18 (adv)` at the bottom would reorder a fight on a guess. A table with
    no `Pos` column still sorts; it keeps its own numbering, because inventing a column the
    note never had is not the app's call.

## EDGE ledger

- **EDGE-I1** — A header without an `Init` cell is not an initiative table. `| Name | HP |`
  gets no context, no bar, no verbs.
- **EDGE-I2** — The context is on when the caret is anywhere in the table, including the
  header and the delimiter row. The verbs read the marker, so a caret on the rule is not a
  refusal.
- **EDGE-I3** — Two initiative tables in one note each hold their own marker. The `round:`
  prop is one per note: a note with two fights shares one counter. Known and honest; the
  way out is one note per fight.
- **EDGE-I4** — A marker the user deleted by hand leaves the table with no turn. `]t` puts
  one on the first body row; the verbs refuse and say `]t to pick a turn`.
- **EDGE-I5** — Several `>` markers (typed by hand, or left by a merge) are not a vote: the
  move clears all of them and writes one.
- **EDGE-I6** — A row deleted while it holds the marker: the next `]t` re-places the turn at
  the first body row rather than refusing.
- **EDGE-I7** — A cell that starts with `>` for the author's own reasons *is* the marker.
  One rule, no second reading.
- **EDGE-I8** — `round:` holding prose (`round: late`) is refused with the value quoted; the
  mode never writes a number over something it cannot read.
- **EDGE-I9** — A note with no frontmatter gets a block when `:round` first runs. A block
  that never closes is refused rather than repaired.
- **EDGE-I10** — Preview mode has no caret and no verbs: refused with `:live`, the same
  sentence `:roll` uses.
- **EDGE-I11** — Inside an entered embed the verbs act on the embedded note's buffer, which
  is the buffer the caret is in. The transitive dirty dot and `:w` fan-out follow the
  existing `touched` bookkeeping.
- **EDGE-I12** — A read-only buffer changes nothing and the verb says so; the status line
  never reports a number that never reached a file (the `change_id` check `:roll` uses).
- **EDGE-I13** — The marker is inside a cell, and a table row starts with `|`, so a `>` in a
  cell is never a quote marker: live preview's blockquote scan reads the line's start.
- **EDGE-I14** — Two windows on one vault reach each other through `apply_disk_changes`,
  which re-reads a clean buffer and leaves a dirty one alone. The same known edge the
  counter-chip ruling records.
- **EDGE-I15** — The initiative test runs on tables the frame already parsed. No second
  table scan per keystroke: the header check is a cell comparison over `table::tables`.
- **EDGE-I16** — `:inspect` under a table whose next line is prose inserts a line rather
  than overwriting it; under a table whose next line is already a statblock embed, it
  rewrites that line.

## Free rides (already built, called out so nobody re-prices them)

- The table model, its grid paint, and per-cell byte ranges (`core::table`,
  `table_view::TablePaint`) — the marker edit is a cell-content splice.
- The frontmatter parser and the `props` index (`core::frontmatter`, schema v3) — the round
  is an ordinary indexed prop the day it is written.
- The embed machinery (P4.0) — `:inspect` is one `![[…#statblock]]` line, and the embed
  renders on the built resolver.
- The pending-edit review path (P2.5b) — the agent's door to the table.
- The gutter marks door (`line::marks`) and the per-row alpha the focus mode uses.

## Not here (and who owns it)

- Cue chips and counter chips — **P7.10**, separate milestone, separate paint.
- The combat log — **P7.8**, a plain table with **no mode** by the parent rule.
- Any auto-advance, any countdown, any "the app noticed the round changed" — refused by the
  manual-tables parent rule.
- Random generators (**P7.3**), encounter budget check (❄️), grid/VTT anything (scope guard).
- A hover card for the statblock instead of `:inspect` — **P6.2** retires `:inspect` when
  embeds get hover cards.

## As built (2026-12-01)

M1–M3 shipped together; M4 is a documentation claim rather than code, and it holds: the
state is plain text in the note, so `read_note` already answers what the table says, whose
turn it is, and what round it is, and the agent's way to change it is the pending-edit
review path. No MCP tool was built.

Two places where the build is not what ruling 10 literally said, both deliberate:

- **The round is not painted beside the header row.** The bar and the dimming shipped;
  the round label did not. Painting a string over the grid means shaping text that is not
  in the buffer inside the line element, which is a different job from a quad, and the
  number is already on screen — `round:` is a frontmatter line the note paints. If the
  label is still wanted, it belongs with the cue chips (P7.10), which need the same
  shaped-text-over-a-row machinery.
- **The `initiative` key context is set but binds nothing.** `]t`/`[t` are the vim
  engine's bracket chords (like `]a`/`[a`) and the verbs are command words, so no key
  needs the context today. It is set because it is how the mode announces itself and what
  a future tracker key will hang from.

**Ruling 11, same day (the user's ask).** `:sort` / the palette's **Sort the rows by
initiative**: `initiative::sort_rows` answers one edit per body row — each a whole line,
which is what lets a row move without any later range drifting — plus the `Pos` cell
rewritten inside the moved text, turn mark kept in front of the number. The caret rides
the row it was standing on, carried as a `(line, column)` pair rather than a byte offset:
the sort rewrites lines in place, so the line *number* a row moved to is stable while its
offset is not.

**And a bug the user found, which was not in the ledger.** `dw` over a cell leaves it
empty, and the column looked impossible to enter: `w`, `L`, `h`, `H` all landed the buffer
caret in it, but the caret was painted in the cell to its *left*. The line element places
the caret through `TablePaint::cell_for`, which matched on the cell's **content** range —
and an empty cell has no content, so the match fell through to "nearest cell on the left".
`CellPaint` now carries the cell's navigation range (`nav_start` / `nav_end`, the padding
and closing pipe) and `cell_for` matches on that, which is what the core's own
`Cell::contains` already does. The lesson is the same one the tracker's first core draft
learned: **an empty cell is not a zero-width cell**, and anything that asks "which cell is
this offset in" has to answer with the region, not the text.

Also learned while building, and worth keeping: a verb that edits **above** the table (the
round, in the frontmatter) moves the caret out of the table if the caret is left at its old
byte offset, and the next verb then refuses a fight the GM is still standing in. The verbs
carry the caret across their own edits instead.

## Milestones

- **M1 — core.** `crates/core/src/initiative.rs`: the header test, the column lookup, the
  marker read/move, the HP and condition grammar, the statblock line, and
  `frontmatter::set_number` (the scalar writer `round:` needs). Pure functions over text,
  every one falsifiable without a window.
- **M2 — the mode's keys and paint.** The `initiative` context on the note when the caret is
  in an initiative table, `]t`/`[t`, the active-row bar, the dimmed rows, the round in the
  header, `docs/keymap.md`.
- **M3 — the verbs.** `:damage`, `:heal`, `:condition`, `:round`, `:inspect` through the
  whole chain (ex word, registry row, action, handler, `docs/commands.md`, the words lint).
- **M4 — the agent's view.** Prove `read_note` answers the table and a proposed edit lands
  with provenance; write it into the docs. No new tool.

## Open questions (shipped on the recommendation; a different answer is a small change)

- **Q1 — does the active row need its own palette role?** Recommendation: not this round.
  A left bar in `accent` plus the marker reads clearly and costs nothing; a *band* would be
  a named role in 21 built-in palettes plus an audit floor, which is a design-language
  round, not a tracker round.
- **Q2 — should `]t` sort by `Init` if the rows are out of order?** Recommendation: no
  (ruling 2). The GM's row order is the turn order; a query can report a table whose `Init`
  column is not monotonic if that ever wants reporting.
- **Q3 — does `:round` also tick conditions for every row at round end?** Recommendation: no
  — conditions tick when the turn leaves a row (ruling 7), which is what the ruled sentence
  says; a round-end sweep would be the app keeping a clock.
