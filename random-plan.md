# Random generators — P7.3 (design pass, 2026-12-07)

The brainstorm ruling (✅, generalized 2026-11-08) is binding and quoted at the bottom.
This plan turns it into milestones. Rulings I need are numbered at the end; answers by
number, one reply.

## What is already built (verified against the tree, 2026-12-07)

- **One operator grammar**: `crates/core/src/query.rs` — `tag:`, `path:`, `link:`,
  `prop:key<op>value`, `modified:`; ANDed; near-miss operators refused out loud
  (`Query::unknown`). No negation operator exists.
- **One reader**: `Db::notes_matching` (`crates/core/src/db/index.rs:1122`) — one
  statement, one row per note.
- **Props indexed**: the `props` table (schema v7) with a `kind` column; comparisons
  read `kind='number'` rows only. `weight:` would be one more key, no schema bump.
- **One query chain**: `query_note::ask` (`crates/core/src/query_note.rs:186`) →
  `Outcome::{Answered{name, rows}, Empty, Refused}` — the same door the picker, the
  embed and MCP use.
- **An RNG with no dependency**: `dice::roll::Rng` (`crates/core/src/dice/roll.rs:25`),
  seeded and deterministic in tests. No `rand` crate anywhere in the workspace, and
  none is added.
- **Provenance logging exists**: `INSERT INTO events` (`db/index.rs:668`) with a
  `provenance` column.
- **`:random` does not exist** — the brainstorm's "generalize `:random`" was forward-
  looking; this item builds the first one.
- **`:props` exists and jumps** to the properties view (`ex.rs:515`); it does not write
  frontmatter. `ex.rs` has no `callout` or `table` word.

## Binding rulings (already ruled — not re-litigating)

1. **The vault structure *is* the table.** A folder of notes is a random table;
   frontmatter carries weights. No table syntax, no new file format.
2. **Query → note is the one general verb** (2026-11-08): run a saved query, write the
   rows into a new note as plain markdown, provenance stamped, undoable. Never
   automatic (manual-tables rule). Explicit, safe, visible.
3. **No mode** for anything here (one-special-table rule). `:random` is a verb with a
   receipt, not a surface with a keymap context.
4. **Lean dependencies**: weighted choice rides `dice::roll::Rng`; no new crate.

## EDGE ledger (settled rules; open questions are below, not here)

- **EDGE-R1**: a `weight:` that does not parse as a number is treated as 1, and the
  receipt names the note — never silently dropped, never a refusal.
- **EDGE-R2**: a `weight:` of 0 or less excludes the note from the draw; the receipt
  counts the exclusions. Below zero is a typo worth seeing, not a second grammar.
- **EDGE-R3**: an operator query that matches nothing is the grammar's own empty
  answer: one sentence, no draw, no invented fallback to "all notes".
- **EDGE-R4**: the draw is one pick per verb run. No `d100` column, no roll table row —
  a random pick is not a dice event, and the `rolls` table stays honest.
- **EDGE-R5**: the query→note verb writes a **new** note only; it never appends to or
  overwrites an existing note. A target name that collides is refused, not suffixed
  (the `:w <name>` rule).
- **EDGE-R6**: the generated note's rows are a plain markdown table — the table model
  reads it, queries can ride it, and nothing about the generation is hidden in
  formatting. Provenance is frontmatter, visible and hand-editable.
- **EDGE-R7**: the RNG seed is time-derived in use and fixed by a test hook; every
  app test pins the pick by seed, never by probability.
- **EDGE-R8**: `:random` with the index off refuses like every other operator surface
  (the index is the reader; there is no unindexed random).

## Milestones (dependency order)

- **M1 — core: weighted draw.** ✅ Shipped. `crates/core/src/random.rs`: candidates as
  `(path, weight)`, one draw by cumulative weight over `dice::roll::Rng`; the weight
  parse rules (EDGE-R1/R2) live here. Pure core tests + falsification battery.
- **M2 — the `:random <operators>` door.** ✅ Shipped `5a6e907`. Parse with
  `core::query`, read candidates
  through `notes_matching`, read `weight:` from the `props` table, draw, open the note
  in the pane with the keyboard, receipt names the pick and the pool
  (`hook: goblin-lair.md — 12 candidates, 2 weightless`). Seed test hook in
  `testhooks.rs`.
- **M3 — the slot-machine spin.** ✅ Shipped `aa2eb52`. The picker-style landing
  cycles candidate names ~0.5 s before settling (brainstorm: "at a table it's
  *fun*"). Motion token `MOTION_DRAW_STEP` in `design-language.md` §7 (Q4 ruled
  yes); the spin task lives on the Workspace so a new draw cancels the old spin.
- **M4 — query → note.** ✅ Shipped (this commit). `:generate <query> [name]`:
  `query_note::ask` on the named `.shq`, rows written into a **new** note as a
  markdown table, provenance frontmatter (`generated-from:` / `generated-on:` —
  two keys, not one string, so the props index can read them), the note opens
  and the write is an ordinary buffer edit — dirty dot, undo, autosave all ride.
  `Empty` refuses to create (EDGE-R3's sibling). Name defaults to the query's name.
- **M5 — the insert verbs (the 2026-11-13 ruling, `todo.md:15`).** ✅ Shipped
  (this commit). `:callout [type]` inserts a callout block at the caret;
  `:table [cols]` inserts a table skeleton; `:props` writes an empty frontmatter
  block at the note head when the note has none (Q6). All three are ordinary
  undoable buffer edits (`workspace/insert.rs`); Q7 shapes ratified as written.
- **M6 — P7.8 rides: the combat log convention.** ✅ Shipped (this commit).
  Docs section + demo-vault example: the session note's fight log as a
  `| Who | What | Amount | Round |` table and two saved `.shq` examples over it.
  **The "no code beyond M5's `:table`" premise was wrong** (verified while
  building): `roll_rows` only indexed lines starting with `!r`, so table cells
  were invisible to any query. Ruled 2026-12-07: extend the scan — cells of
  `|`-rows are roll candidates too (three mutations RED: scan dropped, row-guard
  dropped, line-path double-count).

## Not here

- **Exclude-recent (`not:seen-3-sessions`)** — the grammar has no negation operator,
  and "seen" needs a definition the index can answer honestly. Q3 asks for the ruling;
  whichever way it goes, it is its own follow-up item, not M2.
- **Chained generation** (`:generate encounter` = monster + location + hook assembled
  from a template) — M4's one verb is its foundation; the chain is a later item.
- **Canvas C3 (P6.10)**, **P7.6 secret blocks** — still blocked on their own machinery.
- **A random *table* format** — refused by ruling 1; tagged note-collections are the
  table.

## Open questions (answer by number; recommendation first)

**ALL RESOLVED 2026-12-07 — the user took every recommendation: Q1 bare draws from
all notes; Q2 as EDGE-R1/R2; Q3 defer exclude-recent to its own item; Q4 ship the
spin with a motion token; Q5 `:generate <query> [name]`; Q6 `:props` writes the
block when the note has none, then behaves as today; Q7 the insert shapes as
written.**

1. **Bare `:random`** (no query): draw from **all notes** (receipt says so), or refuse
   and demand a filter? *Recommend: draw from all notes — the verb should answer the
   lazy roll, and the receipt keeps it honest.*
2. **Weight parse rules** as EDGE-R1/R2 (unparseable → 1 + named; ≤0 → excluded +
   counted). Ratify or change? *Recommend: as written.*
3. **Exclude-recent**: (a) defer as its own item (this plan's stance); (b) invent
   `not:` negation in the operator grammar now (general, but a grammar round of its
   own); (c) a `:random`-only flag. *Recommend: (a) defer — nothing else in the
   grammar needs negation yet, and "seen" deserves a real definition.*
4. **The spin**: ship it with a new motion token in `design-language.md` §7
   (explicit ask, ~0.5 s, settles on the pick), or land immediately and keep the spin
   for later? *Recommend: ship it — it was ruled fun in the brainstorm and this is the
   one explicit-ask surface where motion earns its token.*
5. **The query→note verb's name**: `:generate <query> [name]`, or `:make`, `:harvest`,
   `:note`? *Recommend: `:generate` — the brainstorm uses the word, and the palette
   row can say what it does.*
6. **`:props` collision**: (a) `:props` writes the empty frontmatter block when the
   note has none, then behaves as today; (b) a separate verb (`:frontmatter`).
   *Recommend: (a) — one word, one intent ("the note's properties"), and the
   no-frontmatter case is exactly when the view has nothing to show.*
7. **`:table [cols]` shape**: header + 2 empty rows, default 3 columns, caret lands in
   the first cell; `:callout [type]` defaults to `note` and puts the caret on the
   title. Ratify or change? *Recommend: as written.*

## The brainstorm ruling, verbatim (brainstorm.md:1006-1027)

> Generalize `:random` to filters: `:random tag:hook`, `:random type:monster cr<=5`,
> `:random tag:name prefix:orc` — one SQL query over the props/tags index (same
> machinery as search operators). No table syntax at all; tagged note-collections
> replace hand-written d100 tables. Weighting via optional `weight:` property
> (default 1). Exclude-recent: `not:seen-3-sessions` rides backlink timestamps so the
> same hooks don't recur every game. **Slot-machine spin**: the picker cycles
> candidates ~0.5s before landing. **Chained generation**: `:generate encounter` =
> random monster + random location + random hook → assembled into a new note from a
> template, provenance recorded. **Generalized 2026-11-08 into one verb: query →
> note.** Run a saved query, write the rows into a new note as plain markdown,
> provenance stamped, undoable. ... **explicit, safe, and visible** ... Never
> automatic (manual-tables rule).
