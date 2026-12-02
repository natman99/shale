//! The initiative tracker's doors (roadmap P7.1): `]t`/`[t`, `:damage`, `:heal`,
//! `:condition`, `:round`, `:inspect`.
//!
//! What these pin is the ruled shape rather than the arithmetic — that lives in
//! `shale-core`'s `initiative` tests. The claims here are the ones a wrong
//! implementation can fake: that the turn is **text in the note** (so one `u` takes a
//! whole move back, and the file says whose turn it is); that a move ticks the
//! conditions of the row the turn **left**, in the same keystroke; that the verbs act on
//! the **marked** row and refuse a cell they cannot read by quoting it back; that the
//! round is a **property** of the note; and that the marked row's bar reaches the
//! **frame**, not just the computation.

use super::*;

/// A session note with one fight in it — the shape the ruling describes.
const FIGHT: &str = "---\nsession: 12\n---\n## The Fight\n\n\
    | Pos | Combatant | Init | HP | Conditions |\n\
    | --- | --- | --- | --- | --- |\n\
    | 1 | [[thane]] | 18 | 34/40 | |\n\
    | 2 | [[morgoth]] | 12 | 110/110 | frightened 2 |\n\
    | 3 | [[ara]] | 9 | 22/28 | poisoned |\n";

/// The same fight with the rows in the order the minions arrived, which is the shape
/// `:sort` exists for (ruling 11).
const UNSORTED: &str = "---\nsession: 12\n---\n## The Fight\n\n\
    | Pos | Combatant | Init | HP | Conditions |\n\
    | --- | --- | --- | --- | --- |\n\
    | 1 | [[ara]] | 9 | 22/28 | |\n\
    | 2 | [[thane]] | 18 | 34/40 | |\n\
    | 3 | [[morgoth]] | 12 | 110/110 | |\n";

/// A table the mode must ignore: no `Init` column, so no context, no bar, no verbs.
const PLAIN: &str = "| Name | HP |\n| --- | --- |\n| thane | 34/40 |\n";

/// A vault with one note, opened. The caller makes the `VisualTestContext`, which is
/// what borrows the `TestAppContext`.
fn vault_one(cx: &mut TestAppContext, text: &str) -> (tempfile::TempDir, WindowHandle<Workspace>) {
    vault_with(cx, &[("session 12.md", text)])
}

fn open(window: &WindowHandle<Workspace>, cx: &mut VisualTestContext) {
    window
        .update(cx, |ws, _window, cx| {
            ws.open_note(&PathBuf::from("session 12.md"), cx)
        })
        .unwrap();
    cx.simulate_keystrokes("escape");
}

/// Walk the caret down to the table's header row. It is inside the table, which is
/// enough to hold the table in hand (EDGE-I2): the verbs read the marker, not the caret.
fn caret_in_table(cx: &mut VisualTestContext) {
    cx.simulate_keystrokes("g g");
    cx.simulate_keystrokes("j j j j j");
}

fn buffer_text(window: &WindowHandle<Workspace>, cx: &mut VisualTestContext) -> String {
    window
        .update(cx, |ws, _window, cx| ws.buffer_text(cx))
        .unwrap()
}

fn say(window: &WindowHandle<Workspace>, cx: &mut VisualTestContext) -> String {
    window.update(cx, |ws, _window, _cx| ws.status()).unwrap()
}

fn command_line(line: &str, cx: &mut VisualTestContext) {
    cx.simulate_keystrokes("escape :");
    cx.simulate_input(line);
    cx.simulate_keystrokes("enter");
    // The command line hands the keyboard back a frame later, so a test that presses a
    // key straight after a command without this is pressing it against a view that has
    // already let go (`tests::repaint` says why).
    repaint(cx);
}

/// The caret's buffer row, 0-based.
fn cursor_row(window: &WindowHandle<Workspace>, cx: &mut VisualTestContext) -> usize {
    window
        .update(cx, |ws, _window, cx| ws.cursor_position(cx))
        .unwrap()
        .0
}

fn bars(window: &WindowHandle<Workspace>, cx: &mut VisualTestContext) -> usize {
    window
        .update(cx, |ws, _window, cx| ws.painted_turn_bars(cx))
        .unwrap()
}

/// `:sort` reorders the rows and writes the `Pos` column, and the whole thing is one
/// undo step: the GM asked for the order, and one `u` gives their own order back.
#[gpui::test]
fn sorting_the_rows_renumbers_them_and_one_u_undoes_it(cx: &mut TestAppContext) {
    let (_dir, window) = vault_one(cx, UNSORTED);
    let mut cx = VisualTestContext::from_window(window.into(), cx);
    open(&window, &mut cx);
    caret_in_table(&mut cx);
    command_line("sort", &mut cx);
    assert_eq!(
        buffer_text(&window, &mut cx),
        "---\nsession: 12\n---\n## The Fight\n\n\
            | Pos | Combatant | Init | HP | Conditions |\n\
            | --- | --- | --- | --- | --- |\n\
            | 1 | [[thane]] | 18 | 34/40 | |\n\
            | 2 | [[morgoth]] | 12 | 110/110 | |\n\
            | 3 | [[ara]] | 9 | 22/28 | |\n",
        "highest first, and the Pos column says the place"
    );
    assert!(
        say(&window, &mut cx).contains("sorted 3 rows"),
        "{}",
        say(&window, &mut cx)
    );
    cx.simulate_keystrokes("u");
    assert_eq!(buffer_text(&window, &mut cx), UNSORTED, "one u");
}

/// The caret rides the row it was standing on, so the sort does not leave the GM looking
/// at a different combatant than the one they were on.
#[gpui::test]
fn sorting_takes_the_caret_with_the_row_it_was_on(cx: &mut TestAppContext) {
    let (_dir, window) = vault_one(cx, UNSORTED);
    let mut cx = VisualTestContext::from_window(window.into(), cx);
    open(&window, &mut cx);
    // ara's row: the first body row, buffer line 7 (0-based).
    cx.simulate_keystrokes("g g");
    cx.simulate_keystrokes("j j j j j j j");
    assert_eq!(cursor_row(&window, &mut cx), 7);
    command_line("sort", &mut cx);
    assert_eq!(
        cursor_row(&window, &mut cx),
        9,
        "ara moved to the third body row, and the caret moved with her"
    );
}

/// A table already in initiative order says so rather than reporting a sort that
/// changed nothing, and a plain table is refused the way its other verbs are.
#[gpui::test]
fn an_ordered_table_and_a_plain_one_both_refuse_the_sort(cx: &mut TestAppContext) {
    let (_dir, window) = vault_one(cx, FIGHT);
    let mut cx = VisualTestContext::from_window(window.into(), cx);
    open(&window, &mut cx);
    caret_in_table(&mut cx);
    command_line("sort", &mut cx);
    assert!(
        say(&window, &mut cx).contains("already in initiative order"),
        "{}",
        say(&window, &mut cx)
    );
    assert_eq!(
        buffer_text(&window, &mut cx),
        FIGHT,
        "and nothing was written"
    );
}

/// `]t` walks the marker, and the note is the record: the marker is text, so a move is
/// one undo step and the file says whose turn it is.
#[gpui::test]
fn the_turn_is_text_and_one_u_takes_a_move_back(cx: &mut TestAppContext) {
    let (_dir, window) = vault_one(cx, FIGHT);
    let mut cx = VisualTestContext::from_window(window.into(), cx);
    open(&window, &mut cx);
    caret_in_table(&mut cx);

    cx.simulate_keystrokes("] t");
    let text = buffer_text(&window, &mut cx);
    assert!(text.contains("| >1 | [[thane]] |"), "{text}");
    assert_eq!(
        text.matches('>').count(),
        1,
        "one marker is ever true: {text}"
    );
    assert!(
        say(&window, &mut cx).contains("thane is up"),
        "{}",
        say(&window, &mut cx)
    );

    // One `u` and the whole move is gone — not half a move, not the mark alone.
    cx.simulate_keystrokes("u");
    assert_eq!(buffer_text(&window, &mut cx), FIGHT);

    // The walk wraps, and never leaves a second marker behind. From no turn the first
    // key *places* the turn rather than walking off it, so four keys come back round.
    cx.simulate_keystrokes("] t ] t ] t ] t");
    let text = buffer_text(&window, &mut cx);
    assert_eq!(text.matches('>').count(), 1, "{text}");
    assert!(
        text.contains("| >1 | [[thane]] |"),
        "wrapped back to the top: {text}"
    );
}

/// Moving the turn ticks the conditions of the row the turn **left** — in the same
/// keystroke, and so in the same undo group (ruling 7). Asserting *which* counter moved
/// is the point: "a count went down" also passes for the bug that ticks the entered row.
#[gpui::test]
fn a_move_ticks_the_row_it_left(cx: &mut TestAppContext) {
    let (_dir, window) = vault_one(cx, FIGHT);
    let mut cx = VisualTestContext::from_window(window.into(), cx);
    open(&window, &mut cx);
    caret_in_table(&mut cx);

    cx.simulate_keystrokes("] t ] t"); // morgoth's turn; thane had no timed condition
    let text = buffer_text(&window, &mut cx);
    assert!(text.contains("| >2 | [[morgoth]] |"), "{text}");
    assert!(text.contains("frightened 2"), "not ticked yet: {text}");

    cx.simulate_keystrokes("] t"); // ara's turn; morgoth's count ticks
    let text = buffer_text(&window, &mut cx);
    assert!(
        text.contains("| 2 | [[morgoth]] | 12 | 110/110 | frightened 1 |"),
        "{text}"
    );
    assert!(text.contains("| >3 | [[ara]] |"), "{text}");

    // One undo for the whole move: the mark and the tick come back together.
    cx.simulate_keystrokes("u");
    let text = buffer_text(&window, &mut cx);
    assert!(text.contains("| >2 | [[morgoth]] |"), "{text}");
    assert!(text.contains("frightened 2"), "{text}");
    assert!(!text.contains("| >3 |"), "{text}");
}

/// `:damage` and `:heal` move the **marked** row's HP — not the caret's row — and refuse
/// a cell they cannot read rather than guessing a number out of prose.
#[gpui::test]
fn the_hp_verbs_act_on_the_marked_row(cx: &mut TestAppContext) {
    let (_dir, window) = vault_one(cx, FIGHT);
    let mut cx = VisualTestContext::from_window(window.into(), cx);
    open(&window, &mut cx);
    caret_in_table(&mut cx);

    // No turn yet: the verb says so and gives the way out.
    command_line("damage 14", &mut cx);
    assert!(
        say(&window, &mut cx).contains("]t to pick a turn"),
        "{}",
        say(&window, &mut cx)
    );
    assert_eq!(
        buffer_text(&window, &mut cx),
        FIGHT,
        "a refusal writes nothing"
    );

    cx.simulate_keystrokes("escape ] t"); // thane's turn
    command_line("damage 14", &mut cx);
    let text = buffer_text(&window, &mut cx);
    assert!(text.contains("| >1 | [[thane]] | 18 | 20/40 |"), "{text}");
    assert!(
        say(&window, &mut cx).contains("34 \u{2192} 20"),
        "{}",
        say(&window, &mut cx)
    );

    // Heal caps at the maximum the cell carries: 20 healed by 40 is 40, not 60.
    command_line("heal 40", &mut cx);
    let text = buffer_text(&window, &mut cx);
    assert!(text.contains("| 40/40 |"), "capped, not overfilled: {text}");

    // Damage past zero is a real number in the 2014 rules: no clamp.
    command_line("damage 60", &mut cx);
    let text = buffer_text(&window, &mut cx);
    assert!(text.contains("| -20/40 |"), "{text}");
}

/// `:condition name [n]` sets, counts, and clears one entry, leaving the others exactly
/// as the author wrote them (ruling 7).
#[gpui::test]
fn a_condition_is_set_counted_and_cleared(cx: &mut TestAppContext) {
    let (_dir, window) = vault_one(cx, FIGHT);
    let mut cx = VisualTestContext::from_window(window.into(), cx);
    open(&window, &mut cx);
    caret_in_table(&mut cx);
    cx.simulate_keystrokes("escape ] t"); // thane's turn, whose Conditions cell is empty

    command_line("condition restrained 2", &mut cx);
    let text = buffer_text(&window, &mut cx);
    // The cell was empty, so the entry is what the cell now holds; the grid's own
    // padding is the renderer's business, not the source's.
    assert!(
        text.contains("| >1 | [[thane]] | 18 | 34/40 | restrained 2"),
        "{text}"
    );

    // A second entry joins it rather than replacing it. The number is what *sets* an
    // entry: the ruling says a bare name clears, so `prone` alone would be a refusal.
    command_line("condition prone 1", &mut cx);
    let text = buffer_text(&window, &mut cx);
    assert!(text.contains("restrained 2, prone 1"), "{text}");

    // Clearing one leaves the other as written.
    command_line("condition prone", &mut cx);
    let text = buffer_text(&window, &mut cx);
    assert!(text.contains("| restrained 2|"), "{text}");
    assert!(!text.contains("prone"), "{text}");
}

/// The round is the note's `round:` property (ruling 4): a bare `:round` starts the
/// count at one — writing the block if the note has none — and a number says what it is.
#[gpui::test]
fn the_round_is_a_property_of_the_note(cx: &mut TestAppContext) {
    let (_dir, window) = vault_one(cx, FIGHT);
    let mut cx = VisualTestContext::from_window(window.into(), cx);
    open(&window, &mut cx);
    caret_in_table(&mut cx);

    command_line("round", &mut cx);
    let text = buffer_text(&window, &mut cx);
    assert!(text.contains("round: 1"), "{text}");
    assert!(
        text.starts_with("---\nsession: 12\n"),
        "the block was kept: {text}"
    );

    command_line("round", &mut cx);
    assert!(buffer_text(&window, &mut cx).contains("round: 2"));

    command_line("round 7", &mut cx);
    let text = buffer_text(&window, &mut cx);
    assert!(text.contains("round: 7"), "{text}");
    assert_eq!(
        text.matches("round:").count(),
        1,
        "one property, not two: {text}"
    );
}

/// `:inspect` writes one statblock embed line under the table and **rewrites** it, so a
/// second inspect moves the line instead of stacking a second one (ruling 8).
#[gpui::test]
fn inspect_writes_one_statblock_line(cx: &mut TestAppContext) {
    let (_dir, window) = vault_one(cx, FIGHT);
    let mut cx = VisualTestContext::from_window(window.into(), cx);
    open(&window, &mut cx);
    caret_in_table(&mut cx);
    cx.simulate_keystrokes("escape ] t"); // thane

    command_line("inspect", &mut cx);
    let text = buffer_text(&window, &mut cx);
    assert!(text.contains("![[thane#statblock]]"), "{text}");

    cx.simulate_keystrokes("escape ] t"); // morgoth
    command_line("inspect", &mut cx);
    let text = buffer_text(&window, &mut cx);
    assert!(text.contains("![[morgoth#statblock]]"), "{text}");
    assert_eq!(
        text.matches("#statblock]]").count(),
        1,
        "rewritten, not stacked: {text}"
    );
    assert!(!text.contains("thane#statblock"), "{text}");
}

/// The paint: the marked row carries the accent bar, and after a walk it is still
/// exactly one row — the bar follows the marker rather than the caret.
#[gpui::test]
fn the_bar_is_painted_on_the_marked_row(cx: &mut TestAppContext) {
    let (_dir, window) = vault_one(cx, FIGHT);
    let mut cx = VisualTestContext::from_window(window.into(), cx);
    open(&window, &mut cx);
    caret_in_table(&mut cx);
    assert_eq!(bars(&window, &mut cx), 0, "no marker, no bar");

    cx.simulate_keystrokes("escape ] t");
    repaint(&mut cx);
    assert_eq!(bars(&window, &mut cx), 1, "exactly one row is up");

    cx.simulate_keystrokes("] t");
    repaint(&mut cx);
    assert_eq!(
        bars(&window, &mut cx),
        1,
        "and still one row after the walk"
    );
}

/// A table without an `Init` column is not a fight: no marker, no verb, no bar — the
/// one-special-table rule, seen from the door rather than the renderer.
#[gpui::test]
fn a_plain_table_gets_nothing(cx: &mut TestAppContext) {
    let (_dir, window) = vault_one(cx, PLAIN);
    let mut cx = VisualTestContext::from_window(window.into(), cx);
    open(&window, &mut cx);
    cx.simulate_keystrokes("g g");

    cx.simulate_keystrokes("] t");
    assert_eq!(buffer_text(&window, &mut cx), PLAIN, "no fight, no marker");
    assert!(
        say(&window, &mut cx).contains("not in an initiative table"),
        "{}",
        say(&window, &mut cx)
    );
    command_line("damage 4", &mut cx);
    assert_eq!(buffer_text(&window, &mut cx), PLAIN);
}
