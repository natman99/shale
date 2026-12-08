//! The `!p` dice chip (roadmap P4.15 M2, `surfaces-plan.md`): what a line asks for, what
//! the paint answers, and what it refuses to answer.
//!
//! These tests read the readouts a frame **painted**, not the strings the editor could
//! have painted: a chip that is computed but never reaches the screen is a bug of exactly
//! the kind this surface has to survive. The arithmetic itself is pinned in
//! `shale-core`'s `dice` tests; what is pinned here is the wording, the marker, and the
//! places a chip does not belong.

use super::*;

/// A note on screen at a chosen text size. Zoom is the honest lever for "there is no room
/// beside this line": the test window's width is fixed by the harness, and a zoomed note
/// has the same problem a narrow split pane has — the readout is wider than what is left.
fn shown_at(text: &str, size: f32, cx: &mut TestAppContext) -> gpui::WindowHandle<MarkdownEditor> {
    cx.update(|cx| cx.bind_keys(keybindings()));
    let editor = cx.add_window(|_window, cx| MarkdownEditor::new(cx));
    let view = &mut VisualTestContext::from_window(editor.into(), cx);
    editor
        .update(view, |editor, window, cx| {
            editor.set_text(text.to_string(), cx);
            if size > 0. {
                editor.set_font_size(size, cx);
            }
            let focus = editor.focus_handle(cx);
            window.focus(&focus, cx);
        })
        .unwrap();
    for _ in 0..2 {
        view.update(|window, cx| window.draw(cx).clear(cx));
    }
    editor
}

/// The ordinary window.
fn shown(text: &str, cx: &mut TestAppContext) -> gpui::WindowHandle<MarkdownEditor> {
    shown_at(text, 0.0, cx)
}

/// Rows whose readout fit neither length, so the gutter's die mark is speaking instead.
fn guttered<C: gpui::AppContext>(editor: &gpui::WindowHandle<MarkdownEditor>, cx: &C) -> usize {
    editor
        .read_with(cx, |editor, _cx| {
            editor
                .hit_lines
                .iter()
                .filter(|line| line.chip_gutter)
                .count()
        })
        .unwrap()
}

/// The readouts the last frame painted, in the order the rows were painted.
fn painted<C: gpui::AppContext>(
    editor: &gpui::WindowHandle<MarkdownEditor>,
    cx: &C,
) -> Vec<String> {
    editor
        .read_with(cx, |editor, _cx| {
            editor
                .hit_lines
                .iter()
                .filter_map(|line| line.chip.as_ref().map(|chip| chip.to_string()))
                .collect()
        })
        .unwrap()
}

/// An attack roll says what it is in the table's own word, and the average and the crit
/// come along because a hit chance on its own is half the decision.
#[gpui::test]
fn an_attack_roll_reads_out_its_chance(cx: &mut TestAppContext) {
    let editor = shown("!p d20+3 vs AC16\n", cx);
    assert_eq!(
        painted(&editor, cx),
        vec!["40% hits · avg 13.5 · crit 5%"],
        "meeting 16 with d20+3 is 8 faces in 20, and a natural 20 is 1 in 20"
    );
}

/// `DC` is an alias, not a second rule: the numbers are identical and only the verb moves.
#[gpui::test]
fn a_check_says_passes_with_the_same_numbers(cx: &mut TestAppContext) {
    let editor = shown("!p d20+3 vs DC 16\n", cx);
    assert_eq!(
        painted(&editor, cx),
        vec!["40% passes · avg 13.5 · crit 5%"],
        "the same roll against the same number, in a check's vocabulary"
    );
}

/// Ruling D: with nothing to meet, the chip gives the average and the range, and does not
/// pretend to a probability nobody asked for.
#[gpui::test]
fn a_roll_with_no_target_reads_out_an_average_and_a_range(cx: &mut TestAppContext) {
    let editor = shown("!p 2d8+4\n", cx);
    assert_eq!(painted(&editor, cx), vec!["avg 13 · 6–20"]);
}

/// A bare threshold claims neither verb, so the chip states the relation instead.
#[gpui::test]
fn a_bare_threshold_states_the_relation(cx: &mut TestAppContext) {
    let editor = shown("!p 2d6 vs 8\n", cx);
    assert_eq!(
        painted(&editor, cx),
        vec!["41.7% ≥ 8 · avg 7"],
        "15 of 36 outcomes meet 8, and the decimal is what keeps it exact-looking rather than wrong"
    );
}

/// Advantage is the order statistic, not a second d20 added to the pool: 64% rather than
/// the 40% a single die gives, and a crit that is two dice wide instead of one.
#[gpui::test]
fn advantage_raises_the_chance_it_shows(cx: &mut TestAppContext) {
    let editor = shown("!p 2d20kh1+3 vs AC16\n", cx);
    assert_eq!(
        painted(&editor, cx),
        vec!["64% hits · avg 16.8 · crit 9.8%"],
        "the higher of two d20s meets 13 on 11 faces in 20, and shows a 20 on 3.8%"
    );
}

/// The exceptions outrank the arithmetic in both directions: a roll that cannot reach the
/// number still hits on a natural 20.
#[gpui::test]
fn a_roll_that_cannot_reach_the_number_still_hits_on_a_twenty(cx: &mut TestAppContext) {
    let editor = shown("!p 1d20-5 vs AC25\n", cx);
    assert_eq!(
        painted(&editor, cx),
        vec!["5% hits · avg 5.5 · crit 5%"],
        "no face reaches 25 with a -5, so the only hit left is the natural 20"
    );
}

/// Ruling A: the marker is the line's first word. A dice-looking token in a sentence, and
/// a word that merely starts with the marker, are ordinary writing.
#[gpui::test]
fn prose_that_only_looks_like_a_request_gets_no_chip(cx: &mut TestAppContext) {
    let editor = shown(
        "Roll 2d8+4 for the fireball.\n!private notes about the lair\nsee !p in the margin\n",
        cx,
    );
    assert_eq!(
        painted(&editor, cx),
        Vec::<String>::new(),
        "nothing here asked; a chip on a sentence would be a chip on half the note"
    );
}

/// A line that does not compute says so where the number would have been. A silent line
/// cannot be told apart from a line the app never noticed.
#[gpui::test]
fn a_refusal_speaks_where_the_number_would_be(cx: &mut TestAppContext) {
    let editor = shown("!p 4d6kh9\n", cx);
    let chips = painted(&editor, cx);
    assert_eq!(chips.len(), 1, "the line still gets a readout");
    assert_eq!(
        chips[0], "cannot keep 9 of 4: the roll has fewer dice than that",
        "the refusal names what it declined"
    );
}

/// A `!p` inside a fenced block is a line of a snippet, not a request: code blocks hold
/// other people's text, and the chip would be commentary nobody asked for.
#[gpui::test]
fn a_chip_does_not_paint_inside_a_code_fence(cx: &mut TestAppContext) {
    let editor = shown("```\n!p d20 vs AC10\n```\n", cx);
    assert_eq!(
        painted(&editor, cx),
        Vec::<String>::new(),
        "the fence is the note quoting something else"
    );
}

/// The readout is recomputed when the line changes, and the old number does not linger:
/// the cache is keyed to the text, not to the frame.
#[gpui::test]
fn editing_the_line_changes_the_readout(cx: &mut TestAppContext) {
    cx.update(|cx| cx.bind_keys(keybindings()));
    let editor = cx.add_window(|_window, cx| MarkdownEditor::new(cx));
    let view = &mut VisualTestContext::from_window(editor.into(), cx);
    editor
        .update(view, |editor, window, cx| {
            editor.set_text("!p d20+3 vs AC16\n".to_string(), cx);
            let focus = editor.focus_handle(cx);
            window.focus(&focus, cx);
        })
        .unwrap();
    for _ in 0..2 {
        view.update(|window, cx| window.draw(cx).clear(cx));
    }
    assert_eq!(painted(&editor, view).len(), 1);
    editor
        .update(view, |editor, _window, cx| {
            editor.set_text("!p d20+3 vs AC21\n".to_string(), cx);
        })
        .unwrap();
    for _ in 0..2 {
        view.update(|window, cx| window.draw(cx).clear(cx));
    }
    assert_eq!(
        painted(&editor, view),
        vec!["15% hits · avg 13.5 · crit 5%"],
        "faces 18, 19 and 20 meet 21 with +3, and the chip followed the edit"
    );
}

/// A chip belongs to the line that asked, not to the row it happens to land on: a note
/// with several requests paints one per line, each with its own numbers.
#[gpui::test]
fn each_request_gets_its_own_readout(cx: &mut TestAppContext) {
    let editor = shown("!p d20+5 vs AC18\n!p d20+2 vs DC14\n!p 3d6\n", cx);
    assert_eq!(
        painted(&editor, cx),
        vec![
            "40% hits · avg 15.5 · crit 5%",
            "45% passes · avg 12.5 · crit 5%",
            "avg 10.5 · 3–18",
        ],
        "three lines, three readouts, none of them borrowed from a neighbour"
    );
}

/// A pane too narrow for the whole readout gives the one figure that matters rather than
/// a clipped sentence. The line itself is short — a `!p` line is an expression and nothing
/// else — so this is the split-pane case, not the long-prose case.
#[gpui::test]
fn a_narrow_pane_takes_the_short_form(cx: &mut TestAppContext) {
    // Zoomed far enough that the whole readout — about 30 glyphs — no longer fits beside
    // the 16 glyphs of the expression.
    let editor = shown_at("!p d20+3 vs AC16\n", 70., cx);
    assert_eq!(
        painted(&editor, cx),
        vec!["40%"],
        "the chance survives; the average and the crit wait for the hover card"
    );
    assert_eq!(
        guttered(&editor, cx),
        0,
        "the short form fit, so the gutter stays quiet"
    );
}

/// An average-only roll's short form says what the number *is*: a bare `13` in a narrow
/// pane would read as part of the note.
#[gpui::test]
fn a_narrow_pane_keeps_the_average_labelled(cx: &mut TestAppContext) {
    let editor = shown_at("!p 2d8+4\n", 160., cx);
    assert_eq!(painted(&editor, cx), vec!["avg 13"]);
}

// ----- the `!r` roll (roadmap P7.2) ---------------------------------------------

/// An unrolled `!r` line is a question, and the chip says what answers it.
#[gpui::test]
fn an_unrolled_line_reads_as_not_rolled(cx: &mut TestAppContext) {
    let editor = shown("!r 1d20+5\n", cx);
    assert_eq!(painted(&editor, cx), vec!["not rolled \u{2014} :roll"]);
}

/// A rolled line against a target gets the verdict the text itself cannot speak:
/// the file says `17`, only the chip knows that met or beat AC 16.
#[gpui::test]
fn a_rolled_line_against_a_target_says_how_it_landed(cx: &mut TestAppContext) {
    let editor = shown("!r 1d20+5 vs AC16 (Thane) \u{2192} 17 [12, +5]\n", cx);
    assert_eq!(painted(&editor, cx), vec!["hits AC 16"]);
}

/// A rolled line with no target needs no chip: the number is already in the line,
/// and a chip that restates the note is noise.
#[gpui::test]
fn a_rolled_line_without_a_target_gets_no_chip(cx: &mut TestAppContext) {
    let editor = shown("!r 4d6kh3 \u{2192} 15 [6, 5, 4 | 1]\n", cx);
    assert_eq!(painted(&editor, cx), Vec::<String>::new());
}

/// A tail that is not a well-formed result is a scar, not a number: the chip says
/// it cannot read the line rather than inventing a verdict.
#[gpui::test]
fn a_broken_result_says_so(cx: &mut TestAppContext) {
    let editor = shown("!r 1d20 vs 15 \u{2192} seventeen [12]\n", cx);
    assert_eq!(
        painted(&editor, cx),
        vec!["the result on this line cannot be read \u{2014} :roll writes a new one"]
    );
}

/// Type a command line and press enter, workspace edition (the same helper
/// `tests::gm` uses).
fn command_line(line: &str, cx: &mut VisualTestContext) {
    cx.simulate_keystrokes("escape :");
    cx.simulate_input(line);
    cx.simulate_keystrokes("enter");
}

fn open_note(window: &WindowHandle<Workspace>, note: &str, cx: &mut VisualTestContext) {
    window
        .update(cx, |ws, _window, cx| ws.open_note(&PathBuf::from(note), cx))
        .unwrap();
}

fn buffer_text(window: &WindowHandle<Workspace>, cx: &mut VisualTestContext) -> String {
    window
        .update(cx, |ws, _window, cx| ws.buffer_text(cx))
        .unwrap()
}

fn say(window: &WindowHandle<Workspace>, cx: &mut VisualTestContext) -> String {
    window.update(cx, |ws, _window, _cx| ws.status()).unwrap()
}

/// `:roll` on a `!r` line writes the result into the line — the user's ruling that
/// dice may mutate the source — and the status bar reads the roll back.
#[gpui::test]
fn roll_writes_the_result_into_the_line(cx: &mut TestAppContext) {
    let (_dir, window) = vault_with(cx, &[("fight.md", "!r 1d20+5\n")]);
    let mut cx = VisualTestContext::from_window(window.into(), cx);
    open_note(&window, "fight.md", &mut cx);

    command_line("roll", &mut cx);
    cx.simulate_keystrokes("escape");

    let text = buffer_text(&window, &mut cx);
    let line = text.lines().next().unwrap();
    assert!(line.starts_with("!r 1d20+5 \u{2192} "), "{line}");
    assert!(line.contains('[') && line.ends_with(']'), "{line}");
    // The status bar says what came up, in the same shape the line now holds.
    let said = say(&window, &mut cx);
    assert!(said.starts_with("1d20+5 \u{2192} "), "{said}");
}

/// A second `:roll` replaces the result — the annotation never stacks, and one
/// line carries exactly one arrow.
#[gpui::test]
fn reroll_replaces_the_result_it_does_not_stack(cx: &mut TestAppContext) {
    let (_dir, window) = vault_with(cx, &[("fight.md", "!r 2d8+1d6-2\n")]);
    let mut cx = VisualTestContext::from_window(window.into(), cx);
    open_note(&window, "fight.md", &mut cx);

    command_line("roll", &mut cx);
    command_line("reroll", &mut cx);
    cx.simulate_keystrokes("escape");

    let line = buffer_text(&window, &mut cx)
        .lines()
        .next()
        .unwrap()
        .to_string();
    assert_eq!(line.matches('\u{2192}').count(), 1, "{line}");
    assert!(line.starts_with("!r 2d8+1d6-2 \u{2192} "), "{line}");
}

/// A cursor off a `!r` line is refused in words, and the note does not move.
#[gpui::test]
fn roll_off_a_roll_line_says_so_and_changes_nothing(cx: &mut TestAppContext) {
    let (_dir, window) = vault_with(cx, &[("fight.md", "Thane swings.\n")]);
    let mut cx = VisualTestContext::from_window(window.into(), cx);
    open_note(&window, "fight.md", &mut cx);

    command_line("roll", &mut cx);
    cx.simulate_keystrokes("escape");

    assert_eq!(buffer_text(&window, &mut cx), "Thane swings.\n");
    assert_eq!(
        say(&window, &mut cx),
        "not rolled: the cursor is not on a `!r` line"
    );
}

/// The roll is an ordinary buffer edit: `u` takes the result back, and the line
/// returns to asking its question.
#[gpui::test]
fn undo_takes_the_result_back_with_it(cx: &mut TestAppContext) {
    let (_dir, window) = vault_with(cx, &[("fight.md", "!r 1d% vs 30\n")]);
    let mut cx = VisualTestContext::from_window(window.into(), cx);
    open_note(&window, "fight.md", &mut cx);

    command_line("roll", &mut cx);
    cx.simulate_keystrokes("escape");
    assert!(buffer_text(&window, &mut cx).contains('\u{2192}'));

    cx.simulate_keystrokes("u");
    assert_eq!(buffer_text(&window, &mut cx), "!r 1d% vs 30\n");
}

/// A saved roll reaches the `rolls` table, and the row is the annotation's cache:
/// the expression without the result, the total, and the dice as written.
#[gpui::test]
fn a_saved_roll_lands_in_the_rolls_table(cx: &mut TestAppContext) {
    // An indexed vault: the rolls table lives in the vault index, which the plain
    // test window keeps off on purpose.
    let (dir, window) = indexed_vault(cx, &[("fight.md", "!r 1d20+5 vs AC16\n")]);
    let mut cx = VisualTestContext::from_window(window.into(), cx);
    open_note(&window, "fight.md", &mut cx);

    command_line("roll", &mut cx);
    cx.simulate_keystrokes("escape");
    command_line("w", &mut cx);
    cx.simulate_keystrokes("escape");

    // Read the index the way a `.shq` does: a read-only connection, a plain query.
    // The index writer is a thread of its own, so the row may land a moment after
    // the save returns; poll briefly rather than trusting the race.
    let conn = shale_core::db::Db::reader(dir.path())
        .unwrap()
        .expect("the save indexed the note, so there is an index to read");
    let mut waited = 0usize;
    let row = loop {
        let found = conn.query_row(
            "SELECT expr, total, dice FROM rolls WHERE note = 'fight.md'",
            [],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, i64>(1)?,
                    row.get::<_, String>(2)?,
                ))
            },
        );
        match found {
            Ok(row) => break row,
            Err(_) if waited < 100 => {
                std::thread::sleep(std::time::Duration::from_millis(20));
                waited += 1;
            }
            Err(err) => panic!("no rolls row: {err}"),
        }
    };
    let (expr, total, dice) = row;
    assert_eq!(expr, "1d20+5 vs AC16");
    assert!((1..=25).contains(&total), "{total}");
    assert!(dice.contains("+5"), "{dice}");
}

/// The table is a cache of the files, not a ledger of app sessions: a result that
/// reached the note by typing (or an agent's edit, or a restored file) gets its row
/// from the annotation alone — no `:roll` ever ran.
#[gpui::test]
fn an_annotated_line_is_indexed_without_any_roll_command(cx: &mut TestAppContext) {
    let (dir, _window) = indexed_vault(
        cx,
        &[(
            "old.md",
            "the night before:\n!r 4d6kh3 \u{2192} 15 [6, 5, 4 | 1]\n\n!r 1d20\n",
        )],
    );
    let conn = shale_core::db::Db::reader(dir.path())
        .unwrap()
        .expect("the startup pass indexed the note");
    // Exactly one row: the rolled line. The unrolled `!r` is a question, not an
    // event, and gets no row of its own.
    let rows: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM rolls WHERE note = 'old.md'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(rows, 1);
    let (expr, total, dice): (String, i64, String) = conn
        .query_row(
            "SELECT expr, total, dice FROM rolls WHERE note = 'old.md'",
            [],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .unwrap();
    assert_eq!(expr, "4d6kh3");
    assert_eq!(total, 15);
    assert_eq!(dice, "6, 5, 4 | 1");
}

/// A preview view has no caret, so `:roll` is not something it can do — the chip
/// says `not rolled` and stops there, rather than advertising a command the view
/// will refuse.
#[gpui::test]
fn a_preview_chip_promises_nothing_it_cannot_keep(cx: &mut TestAppContext) {
    let editor = shown("!r 1d20 vs AC16\n", cx);
    editor
        .update(cx, |editor, _window, cx| {
            editor.set_view(crate::editor::View::Preview, cx);
        })
        .unwrap();
    let mut view = VisualTestContext::from_window(editor.into(), cx);
    for _ in 0..2 {
        view.update(|window, cx| window.draw(cx).clear(cx));
    }
    assert_eq!(
        painted(&editor, cx),
        vec!["not rolled"],
        "the preview chip names the state, not a command it will refuse"
    );
}

/// And the refusal itself names the way out: preview cannot point at a line, so
/// `:roll` there answers with the view that can.
#[gpui::test]
fn rolling_in_preview_names_the_way_out(cx: &mut TestAppContext) {
    let editor = shown("!r 1d20 vs AC16\n", cx);
    let refused = editor
        .update(cx, |editor, _window, cx| {
            editor.set_view(crate::editor::View::Preview, cx);
            editor.roll_at_caret(cx).err().unwrap_or_default()
        })
        .unwrap();
    assert_eq!(refused, "preview has no caret \u{2014} :live to roll");
}

/// The badges this frame painted, counted from the paint records rather than the
/// buffer: a pill computed but never drawn is a bug of exactly this surface's kind.
fn badges<C: gpui::AppContext>(editor: &gpui::WindowHandle<MarkdownEditor>, cx: &C) -> usize {
    editor
        .read_with(cx, |editor, _cx| {
            editor
                .hit_lines
                .iter()
                .filter(|line| line.roll_badge)
                .count()
        })
        .unwrap()
}

/// A roll cue the caret is not on wears a die pill and hides its `!r`: the line
/// reads as a cue, not as syntax. The file keeps the marker — this is paint, and
/// the room the marker left is where the pill stands.
#[gpui::test]
fn a_roll_cue_wears_a_badge_and_hides_its_marker(cx: &mut TestAppContext) {
    let editor = shown("the party sets up:\n\n!r 1d20+5 vs AC16\n", cx);
    assert_eq!(badges(&editor, cx), 1, "the cue row painted its pill");
    let painted = editor
        .read_with(cx, |editor, _cx| editor.painted_text())
        .unwrap();
    assert!(
        painted[2].contains("1d20+5 vs AC16"),
        "the expression stands where the marker was: {:?}",
        painted[2]
    );
    assert!(
        !painted.iter().any(|line| line.contains("!r")),
        "the marker is not painted anywhere: {painted:?}"
    );
}

/// The marker comes back on the row the caret stands on — the live-preview rule
/// every hidden marker follows — and the pill goes with it, because a cue being
/// edited is syntax again.
#[gpui::test]
fn the_cue_shows_its_marker_to_the_caret_it_stands_on(cx: &mut TestAppContext) {
    let editor = shown("!r 1d20\n", cx);
    assert_eq!(badges(&editor, cx), 0, "the caret's own row wears no pill");
    let painted = editor
        .read_with(cx, |editor, _cx| editor.painted_text())
        .unwrap();
    assert!(
        painted[0].contains("!r"),
        "the source is visible: {painted:?}"
    );
}

/// A probability line is a different surface: its readout chip already speaks at
/// the line's end, and its marker stays put until that badge is ruled too.
#[gpui::test]
fn a_probability_line_keeps_its_marker(cx: &mut TestAppContext) {
    let editor = shown("odds, checked later:\n\n!p d20+3 vs AC16\n", cx);
    assert_eq!(badges(&editor, cx), 0, "no pill on a `!p` row");
    let painted = editor
        .read_with(cx, |editor, _cx| editor.painted_text())
        .unwrap();
    assert!(painted[2].contains("!p"), "the marker stays: {painted:?}");
}

/// A `!r` inside a code fence is a line of a snippet, not a request — the same
/// refusal the readout chip makes, so the badge must make it too.
#[gpui::test]
fn a_roll_line_inside_a_code_fence_wears_nothing(cx: &mut TestAppContext) {
    let editor = shown("a snippet:\n```\n!r 1d20\n```\n", cx);
    assert_eq!(badges(&editor, cx), 0, "a fenced `!r` wears no pill");
    let painted = editor
        .read_with(cx, |editor, _cx| editor.painted_text())
        .unwrap();
    assert!(
        painted.iter().any(|line| line.contains("!r")),
        "the snippet shows its source: {painted:?}"
    );
}

/// A combat log table is a log a query can read (P7.8, ruled 2026-12-07): an
/// annotated roll inside a `|` cell is the same fact as the same roll on its own
/// line, and the `rolls` table holds it the same way.
#[gpui::test]
fn a_roll_inside_a_table_cell_is_indexed(cx: &mut TestAppContext) {
    let (dir, _window) = indexed_vault(
        cx,
        &[(
            "sessions/Session 1.md",
            "## Combat log\n\n\
             | Who | What | Amount | Session |\n\
             | --- | --- | --- | --- |\n\
             | goblin | bite | !r 2d6+2 \u{2192} 9 [3, 4, +2] | 1 |\n\
             | morgoth | club | !r 1d8+5 \u{2192} 11 [6, +5] | 1 |\n\n\
             prose with a | pipe | in it stays prose: | !r 1d8 \u{2192} 3 [3] |\n",
        )],
    );
    let conn = shale_core::db::Db::reader(dir.path())
        .unwrap()
        .expect("the startup pass indexed the note");
    // Exactly the two table rolls. The separator row answers nothing, and the
    // prose line — which merely contains a pipe — is not a table row.
    let (rows, total): (i64, i64) = conn
        .query_row(
            "SELECT COUNT(*), SUM(total) FROM rolls WHERE note = 'sessions/Session 1.md'",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!(rows, 2, "the table's two rolls, and nothing from the prose");
    assert_eq!(total, 20, "9 + 11 — the rollup answers over the table");
}

/// `:roll` reaches into a table cell (P7.8, ruled 2026-12-07): the caret inside
/// a combat-log row's `!r` cell rolls it and writes the result back in place,
/// pipes and padding intact.
#[gpui::test]
fn roll_works_inside_a_table_cell(cx: &mut TestAppContext) {
    let (_dir, window) = vault_with(
        cx,
        &[(
            "fight.md",
            "| Who | What | Amount | Round |\n\
             | --- | --- | --- | --- |\n\
             | Thane | longsword | !r 1d8+3 | 1 |\n",
        )],
    );
    let mut cx = VisualTestContext::from_window(window.into(), cx);
    open_note(&window, "fight.md", &mut cx);
    // Walk to the Amount cell of the data row: down two, then find the `!`.
    cx.simulate_keystrokes("escape");
    cx.simulate_keystrokes("j j");
    cx.simulate_keystrokes("0 l l l l l l l l l l l l l l l l l l l l l"); // into the Amount cell

    command_line("roll", &mut cx);
    cx.simulate_keystrokes("escape");

    let text = buffer_text(&window, &mut cx);
    let row = text.lines().nth(2).unwrap();
    assert!(
        row.starts_with("| Thane | longsword | !r 1d8+3 \u{2192} ") && row.ends_with(" | 1 |"),
        "the annotation landed in the cell, the pipes stayed put: {row}"
    );
    let said = say(&window, &mut cx);
    assert!(said.starts_with("1d8+3 \u{2192} "), "{said}");

    // One `u` takes the roll back to the cell as written.
    cx.simulate_keystrokes("escape u");
    assert_eq!(
        buffer_text(&window, &mut cx).lines().nth(2).unwrap(),
        "| Thane | longsword | !r 1d8+3 | 1 |",
        "one undo step is one roll"
    );
}

/// A caret in a table cell that holds no roll is refused with the sentence that
/// names both doors.
#[gpui::test]
fn roll_off_a_roll_cell_in_a_table_says_so(cx: &mut TestAppContext) {
    let (_dir, window) = vault_with(
        cx,
        &[(
            "fight.md",
            "| Who | What | Amount | Round |\n\
             | --- | --- | --- | --- |\n\
             | Thane | longsword | !r 1d8+3 | 1 |\n",
        )],
    );
    let mut cx = VisualTestContext::from_window(window.into(), cx);
    open_note(&window, "fight.md", &mut cx);
    cx.simulate_keystrokes("escape");
    cx.simulate_keystrokes("j j");
    cx.simulate_keystrokes("0 f w"); // the What cell, which holds no roll

    command_line("roll", &mut cx);
    cx.simulate_keystrokes("escape");

    assert_eq!(
        say(&window, &mut cx),
        "not rolled: the cursor is not on a `!r` line or in a `!r` table cell"
    );
    assert_eq!(
        buffer_text(&window, &mut cx).lines().nth(2).unwrap(),
        "| Thane | longsword | !r 1d8+3 | 1 |",
        "the refusal changed nothing"
    );
}
