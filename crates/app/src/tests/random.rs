//! The random draw's door (roadmap P7.3, `random-plan.md` M2).
//!
//! Every test seeds the draw through the `DrawSeed` global (EDGE-R7): the pick is a
//! pinned fact, never a coin flip the test hopes through. The draw's own arithmetic
//! is `shale_core::random`'s tests; these pin the door — the grammar's refusals, the
//! receipt's counts, and the fact that the pick opens like any other opening.

use super::*;
use crate::workspace::random::DrawSeed;

/// Type a command line and press enter, then run the spin to its end: the
/// draw's landing is a chain of timers, and the test scheduler arms one timer
/// per clock advance, so the pump is the same loop `beats.rs` uses.
fn command_line(line: &str, cx: &mut VisualTestContext) {
    cx.simulate_keystrokes("escape :");
    cx.simulate_input(line);
    cx.simulate_keystrokes("enter");
    cx.simulate_keystrokes("escape");
    finish_spin(cx);
}

/// Walk the test clock past the spin (~0.5 s of 80 ms steps) and park after
/// each step, which is what lets the timed landing finish.
fn finish_spin(cx: &mut VisualTestContext) {
    for _ in 0..20 {
        cx.background_executor
            .advance_clock(std::time::Duration::from_millis(100));
        cx.run_until_parked();
    }
}

/// The status line, where the draw reports itself.
fn say(window: &WindowHandle<Workspace>, cx: &mut VisualTestContext) -> String {
    window.update(cx, |ws, _window, _cx| ws.status()).unwrap()
}

/// Pin the draw: a window with `DrawSeed` set draws the same note every time.
fn seed(window: &WindowHandle<Workspace>, seed: u64, cx: &mut TestAppContext) {
    window
        .update(cx, |_ws, _window, cx| cx.set_global(DrawSeed(seed)))
        .unwrap();
}

/// Three hooks and a monster: the hooks answer `tag:hook`, and their weights are
/// the door's reading exercise — one plain, one excluded by zero, one a word.
const HOOKS: &[(&str, &str)] = &[
    ("hooks/alpha.md", "---\ntags: hook\n---\n# Alpha\n"),
    (
        "hooks/bravo.md",
        "---\ntags: hook\nweight: 0\n---\n# Bravo\n",
    ),
    (
        "hooks/church.md",
        "---\ntags: hook\nweight: high\n---\n# Church\n",
    ),
    ("monsters/goblin.md", "---\ntype: monster\n---\n# Goblin\n"),
];

fn hooked_vault(cx: &mut TestAppContext) -> (tempfile::TempDir, WindowHandle<Workspace>) {
    indexed_vault(cx, HOOKS)
}

#[gpui::test]
fn a_filtered_draw_opens_a_note_and_says_the_pool(cx: &mut TestAppContext) {
    let (_dir, window) = hooked_vault(cx);
    seed(&window, 777, cx);
    let cx = &mut VisualTestContext::from_window(window.into(), cx);

    command_line("random tag:hook", cx);

    let (_rows, open) = state(&window, cx);
    assert!(
        open == "hooks/alpha.md" || open == "hooks/church.md",
        "the draw opened {open} — a hook that could draw"
    );
    let receipt = say(&window, cx);
    assert!(
        receipt.contains("3 candidates"),
        "the receipt counts the pool: {receipt}"
    );
    assert!(
        receipt.contains("1 without a number"),
        "the word-weighted note is named in the receipt: {receipt}"
    );
    assert!(
        receipt.contains("1 excluded"),
        "the zero-weighted note is counted out: {receipt}"
    );
}

#[gpui::test]
fn the_same_seed_draws_the_same_note(cx: &mut TestAppContext) {
    let (_dir, window) = hooked_vault(cx);
    seed(&window, 4242, cx);
    let cx = &mut VisualTestContext::from_window(window.into(), cx);

    command_line("random tag:hook", cx);
    let first = state(&window, cx).1;
    command_line("random tag:hook", cx);
    let second = state(&window, cx).1;
    assert_eq!(first, second, "a fixed seed is a fixed pick");
}

#[gpui::test]
fn a_zero_weight_never_draws(cx: &mut TestAppContext) {
    let (_dir, window) = hooked_vault(cx);
    let cx = &mut VisualTestContext::from_window(window.into(), cx);
    // Twenty seeds, and Bravo — weight 0 — is never the pick.
    for seed_value in 0..20u64 {
        seed(&window, seed_value, cx);
        command_line("random tag:hook", cx);
        let open = state(&window, cx).1;
        assert_ne!(
            open, "hooks/bravo.md",
            "seed {seed_value} drew an excluded note"
        );
    }
}

#[gpui::test]
fn a_bare_draw_offers_the_whole_vault(cx: &mut TestAppContext) {
    let (_dir, window) = hooked_vault(cx);
    seed(&window, 7, cx);
    let cx = &mut VisualTestContext::from_window(window.into(), cx);

    command_line("random", cx);

    let (_rows, open) = state(&window, cx);
    assert!(!open.is_empty(), "the bare draw opened {open}");
    let receipt = say(&window, cx);
    assert!(
        receipt.contains("4 candidates"),
        "the bare draw's pool is the whole vault: {receipt}"
    );
}

#[gpui::test]
fn the_spin_cycles_the_pool_before_the_pick_lands(cx: &mut TestAppContext) {
    let (_dir, window) = hooked_vault(cx);
    seed(&window, 777, cx);
    let vcx = &mut VisualTestContext::from_window(window.into(), cx);

    // The same keystrokes `command_line` makes, without the park: the spin is
    // the point, so the note must still be unopened while the names cycle. One
    // step of the test clock starts the task and lets the first names show.
    vcx.simulate_keystrokes("escape :");
    vcx.simulate_input("random tag:hook");
    vcx.simulate_keystrokes("enter");
    vcx.simulate_keystrokes("escape");
    // Tick, do not park: parking runs the timers to the end, and the spin's
    // whole point is the half second before the pick lands.
    vcx.background_executor
        .advance_clock(std::time::Duration::from_millis(100));
    vcx.background_executor
        .dispatcher()
        .as_test()
        .unwrap()
        .tick(false);

    let (_rows, open) = state(&window, vcx);
    assert!(open.is_empty(), "the pick has not landed yet");
    let receipt = say(&window, vcx);
    assert!(
        receipt.contains("drawing… hooks/"),
        "the status line is cycling the pool: {receipt}"
    );

    // And it is cycling, not freezing: one more step shows a different name.
    // (A cycle stuck on one name — the pick, say — would pass the assert above.)
    vcx.background_executor
        .advance_clock(std::time::Duration::from_millis(100));
    vcx.background_executor
        .dispatcher()
        .as_test()
        .unwrap()
        .tick(false);
    let next = say(&window, vcx);
    assert_ne!(
        next, receipt,
        "the spin moves between candidates: {receipt:?} then {next:?}"
    );

    cx.run_until_parked();
    finish_spin(vcx);
    let (_rows, open) = state(&window, vcx);
    assert!(
        open == "hooks/alpha.md" || open == "hooks/church.md",
        "the spin landed on a drawable hook: {open}"
    );
}

#[gpui::test]
fn a_pool_of_one_skips_the_spin(cx: &mut TestAppContext) {
    let (_dir, window) = indexed_vault(
        cx,
        &[
            ("hooks/only.md", "---\ntags: hook\n---\n# Only\n"),
            ("other.md", "# Other\n"),
        ],
    );
    seed(&window, 3, cx);
    let cx = &mut VisualTestContext::from_window(window.into(), cx);

    cx.simulate_keystrokes("escape :");
    cx.simulate_input("random tag:hook");
    cx.simulate_keystrokes("enter");
    cx.simulate_keystrokes("escape");

    // No park: a pool of one has nothing to cycle, so the pick is already open.
    let (_rows, open) = state(&window, cx);
    assert_eq!(open, "hooks/only.md", "one candidate lands at once");
}

#[gpui::test]
fn a_near_miss_operator_is_refused_not_drawn(cx: &mut TestAppContext) {
    let (_dir, window) = hooked_vault(cx);
    seed(&window, 7, cx);
    let cx = &mut VisualTestContext::from_window(window.into(), cx);

    command_line("random tags:hook", cx);

    let receipt = say(&window, cx);
    assert!(
        receipt.contains("not an operator: tags:hook"),
        "the grammar's own refusal: {receipt}"
    );
}

#[gpui::test]
fn a_word_is_refused_because_the_draw_picks_notes(cx: &mut TestAppContext) {
    let (_dir, window) = hooked_vault(cx);
    let cx = &mut VisualTestContext::from_window(window.into(), cx);

    command_line("random goblin", cx);

    let receipt = say(&window, cx);
    assert!(
        receipt.contains("the draw picks notes"),
        "words search lines, not notes: {receipt}"
    );
}

#[gpui::test]
fn nothing_matching_is_the_grammars_empty_answer(cx: &mut TestAppContext) {
    let (_dir, window) = hooked_vault(cx);
    let cx = &mut VisualTestContext::from_window(window.into(), cx);

    command_line("random tag:never", cx);

    let receipt = say(&window, cx);
    assert!(
        receipt.contains("nothing matches"),
        "no quiet fallback: {receipt}"
    );
}

#[gpui::test]
fn a_vault_without_an_index_refuses_the_draw(cx: &mut TestAppContext) {
    let mut config = test_config();
    config.index.enabled = false;
    let (_dir, window) = indexed_vault_with(cx, HOOKS, config);
    let cx = &mut VisualTestContext::from_window(window.into(), cx);

    command_line("random tag:hook", cx);

    let receipt = say(&window, cx);
    assert!(
        receipt.contains("this vault has none"),
        "the index is the reader: {receipt}"
    );
}
