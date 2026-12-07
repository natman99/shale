#!/usr/bin/env python3
"""Falsification battery for the P7.10 chip round (2026-12-06).

Each mutation breaks one load-bearing rule; the named tests must go RED with
that test's own `FAILED` line. Verdict rules from the repo's hard-won notes:

- an anchor must be present exactly once BEFORE any write (checked for every
  mutation up front; any miss aborts the whole run before a byte changes);
- a red counts only when a NAMED test's `... FAILED` line is in the output and
  `test result:` printed at all — a cargo that refused to start is not a pin;
- a mutation that does not compile (`error[E`) is reported as such, not pinned;
- pristine text is snapshotted in memory and restored in `finally`, then
  verified by hash — never `git checkout` while the round's work is uncommitted;
- the seconds each mutation takes print, because a sub-second red is the tell
  of a cargo that never ran.

Run through the terminal tool (not an execute_code cell: a 300 s kill skips
the `finally`). Pass mutation indexes as argv to split a long battery across
calls: `python3 scripts/falsify_battery.py 0 1 2 3`.
"""
import hashlib
import subprocess
import sys
import time

ROOT = "."

# (file, old, new, [(crate, [test names])], what the rule is)
MUTATIONS = [
    (
        "crates/core/src/chips.rs",
        """            let &(row, value, ref digits, max) = match found.as_slice() {
                [one] => one,
                _ => return None,
            };""",
        """            let &(row, value, ref digits, max) = match found.as_slice() {
                [one, ..] => one,
                [] => return None,
            };""",
        [
            ("shale-core", ["two_number_rows_are_ambiguous_and_neither_gets_an_affordance"]),
            ("shale-app", ["tests::chips::an_ambiguous_counter_paints_no_bar"]),
        ],
        "EDGE-C2: two number rows in one box refuse the affordance entirely",
    ),
    (
        "crates/core/src/chips.rs",
        """    let head = headings.iter().rev().find(|h| {
        if inclusive {
            h.line <= line
        } else {
            h.line < line
        }
    })?;""",
        """    let _ = (line, inclusive);
    let head = headings.first()?;""",
        [
            ("shale-core", ["a_cue_before_any_heading_is_unanchored_and_invents_nothing"]),
            ("shale-app", ["tests::chips::an_unanchored_cue_paints_no_hint"]),
        ],
        "the cue's anchor is the heading ABOVE it, never one invented from below",
    ),
    (
        "crates/app/src/editor/input.rs",
        "                if counter.value >= counter.max {",
        "                if false {",
        [("shale-app", ["tests::chips::a_tick_stops_at_the_maximum"])],
        "ruling B: the tick stops at the maximum; past full the bar would lie",
    ),
    (
        "crates/app/src/editor/input.rs",
        """                .gm
                .as_ref()
                .filter(|p| p.band.0 <= local_x && local_x <= p.band.1)""",
        """                .gm
                .as_ref()
                .filter(|_| false)""",
        [
            (
                "shale-app",
                [
                    "tests::chips::a_chip_click_leaves_the_caret_where_it_was",
                    "tests::chips::clicking_the_bar_ticks_the_number_in_place",
                ],
            )
        ],
        "the painted band wins the click over the caret (ruling I)",
    ),
    (
        "crates/app/src/editor/initiative.rs",
        """            let mut buffer = self.buffer.borrow_mut();
            buffer.begin_undo_group();""",
        """            let mut buffer = self.buffer.borrow_mut();""",
        [("shale-app", ["tests::chips::one_undo_returns_the_number"])],
        "EDGE-C5: the tick is ONE undo group",
    ),
    (
        "crates/app/src/editor/overlay.rs",
        """                if block.kind == BlockKind::Embed && !block.entered {
                    Self::body_chips(&texts)""",
        """                if false {
                    Self::body_chips(&texts)""",
        [
            (
                "shale-app",
                [
                    "tests::chips::ticking_a_counter_on_a_view_embed_edits_the_source_note",
                    "tests::chips::clicking_a_cue_on_a_view_embed_copies_the_track_name",
                ],
            )
        ],
        "EDGE-C11: a view embed's body is scanned for chips (joined whole)",
    ),
    (
        "crates/app/src/editor/overlay.rs",
        """            gm: embed_chips
                .iter()
                .find(|(at, _)| *at == end)
                .map(|(_, chip)| chip.clone()),""",
        "            gm: None,",
        [
            (
                "shale-app",
                ["tests::chips::ticking_inside_the_entered_block_edits_the_embed_buffer"],
            )
        ],
        "EDGE-C12: the entered block's rows carry the embedded note's chips",
    ),
    (
        "crates/app/src/editor/input.rs",
        """                    hit.bounds.top() <= event.position.y
                        && event.position.y < hit.bounds.bottom()
                        && band.band.0 <= local_x
                        && local_x <= band.band.1
                })""",
        """                    hit.bounds.top() <= event.position.y
                        && event.position.y < hit.bounds.bottom()
                })""",
        [
            (
                "shale-app",
                [
                    "tests::chips::ticking_a_counter_on_a_view_embed_edits_the_source_note",
                    "tests::chips::clicking_a_cue_on_a_view_embed_copies_the_track_name",
                    "tests::chips::a_click_on_an_embedded_row_outside_the_band_enters_instead",
                ],
            )
        ],
        "a phantom row's chip band answers before the row's enter-the-embed answer",
    ),
    (
        "crates/app/src/workspace/notes.rs",
        """                let Some(note) = self.note_entry(&path, cx) else {
                    return;
                };
                let active = self.pane().active;""",
        """                let Some(note) = self.note_entry(&path, cx) else {
                    return;
                };
                let _ = note;
                return;
                #[allow(unreachable_code)]
                let active = self.pane().active;""",
        [
            (
                "shale-app",
                ["tests::chips::ticking_a_counter_on_a_view_embed_edits_the_source_note"],
            )
        ],
        "ruling Q1: the ticked note materialises a tab — unsaved work has a visible home",
    ),
    (
        "crates/app/src/editor/render.rs",
        "                                gm: if block {",
        "                                gm: if false {",
        [("shale-app", ["tests::chips::a_counter_inside_a_fence_is_a_snippet"])],
        "a counter inside a fence is code, not a box (the dice rule, kept)",
    ),
    (
        "crates/app/src/editor/input.rs",
        "            hit.gm.as_ref().is_some_and(|p| {",
        "            false && hit.gm.as_ref().is_some_and(|p| {",
        [
            (
                "shale-app",
                ["tests::chips::ticking_inside_the_entered_block_edits_the_embed_buffer"],
            )
        ],
        "the entered block's chip band is asked before the caret (embed_hits arm)",
    ),
    (
        "crates/app/src/editor/input.rs",
        '                        "{name}: {} → {moved}",',
        '                        "{name}: {} -> {moved}",',
        [
            (
                "shale-app",
                ["tests::chips::clicking_the_bar_ticks_the_number_in_place"],
            )
        ],
        "CONTROL: the receipt string is asserted, so the branch is reached",
    ),
]


def run_tests(crate, tests):
    """Run the named tests; return (output, seconds)."""
    cmd = ["cargo", "test", "-p", crate, "--", *tests]
    start = time.time()
    proc = subprocess.run(cmd, cwd=ROOT, capture_output=True, text=True)
    return proc.stdout + proc.stderr, time.time() - start


def main():
    wanted = [int(a) for a in sys.argv[1:]] or list(range(len(MUTATIONS)))
    chosen = [(i, MUTATIONS[i]) for i in wanted]

    # Pre-check every anchor against the pristine text BEFORE the first write:
    # one miss aborts the whole run with the tree untouched.
    snapshots = {}
    for i, (file, old, new, _, _) in chosen:
        if file not in snapshots:
            snapshots[file] = open(file).read()
        count = snapshots[file].count(old)
        if count != 1:
            print(f"ABORT: mutation {i} anchor occurs {count}x in {file}")
            sys.exit(2)

    results = []
    try:
        for i, (file, old, new, suites, rule) in chosen:
            original = snapshots[file]
            mutated = original.replace(old, new, 1)
            open(file, "w").write(mutated)
            try:
                broke = []
                note = []
                total_s = 0.0
                for crate, tests in suites:
                    out, secs = run_tests(crate, tests)
                    total_s += secs
                    if "error[E" in out or "could not compile" in out:
                        note.append(f"{crate}: DID NOT COMPILE")
                        continue
                    if "test result:" not in out:
                        note.append(f"{crate}: cargo never ran")
                        continue
                    for t in tests:
                        if f"{t} ... FAILED" in out:
                            broke.append(t)
                        elif f"{t} ... ok" in out:
                            note.append(f"witness stayed green: {t}")
                # Pinned = at least one named test went red by name, and nothing
                # about the run was a cargo failure. A witness that stays green is
                # informational: it pins a neighbouring rule, not this mutation's.
                verdict = "PINNED" if broke and not any("DID NOT COMPILE" in n or "never ran" in n for n in note) else "CHECK"
                results.append((i, verdict, total_s, rule, broke + note))
                print(f"[{i}] {verdict} ({total_s:.1f}s) {rule}")
                for b in broke + note:
                    print(f"      {b}")
            finally:
                open(file, "w").write(original)
                if hashlib.sha256(open(file).read().encode()).hexdigest() != hashlib.sha256(original.encode()).hexdigest():
                    print(f"RESTORE FAILED for {file} — STOP")
                    sys.exit(3)
    finally:
        # Verify every touched file is pristine, whatever happened above.
        bad = [f for f, text in snapshots.items() if open(f).read() != text]
        if bad:
            print(f"TREE NOT PRISTINE: {bad}")
            sys.exit(3)

    pinned = sum(1 for _, v, *_ in results if v == "PINNED")
    print(f"\n{pinned}/{len(results)} pinned")
    for i, v, s, rule, extra in results:
        if v != "PINNED":
            print(f"  {v}: [{i}] {rule} {extra}")


if __name__ == "__main__":
    main()
