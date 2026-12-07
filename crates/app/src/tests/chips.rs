//! Session-linked chips (roadmap P7.10 M2/M3): what the frame paints beside a cue
//! or counter box, and what clicking that paint does.
//!
//! The paint is the contract. These tests read the `HitLine` records the last frame
//! filed — the same records the click reads — so "the bar was computed" and "the bar
//! reached the screen" cannot be different claims. The scan's own arithmetic is
//! pinned in `shale-core`'s `chips` tests; what is pinned here is the paint, the
//! click, the receipt, and the ruling's own test: two counters, tick one, the other
//! is byte-identical.

use super::*;

/// A scene with both boxes under a heading: the cue is anchored to `The Fall`,
/// the counter has one number row.
const SCENE: &str =
    "# Act I\n\n## The Fall\n\n> [!cue] The Apotheosis\n\n> [!counter] Unmaking clock\n> 4 / 5\n";

fn opened(cx: &mut TestAppContext, text: &str) -> (tempfile::TempDir, WindowHandle<Workspace>) {
    let (dir, window) = vault_with(cx, &[("scene.md", text)]);
    let mut vcx = VisualTestContext::from_window(window.into(), cx);
    window
        .update(&mut vcx, |ws, _window, cx| {
            ws.open_note(&PathBuf::from("scene.md"), cx)
        })
        .unwrap();
    vcx.simulate_keystrokes("escape");
    (dir, window)
}

/// The session-linked readouts the last frame painted: kind, the band's left and
/// right edges in **window** pixels, and the row's top and bottom. The click reads
/// the same records; the tests click where the paint says it painted.
fn gm_bands(
    window: &WindowHandle<Workspace>,
    cx: &mut VisualTestContext,
) -> Vec<(String, f32, f32, f32, f32)> {
    window
        .update(cx, |ws, _window, cx| {
            let editor = ws
                .pane()
                .active_tab()
                .editor()
                .cloned()
                .expect("the note is open");
            editor.read_with(cx, |editor, _cx| {
                editor
                    .hit_lines
                    .iter()
                    .filter_map(|line| {
                        let painted = line.gm.as_ref()?;
                        let kind = match &painted.chip {
                            crate::line::GmChip::Cue(_) => "cue",
                            crate::line::GmChip::Counter(_) => "counter",
                        };
                        Some((
                            kind.to_string(),
                            (line.bounds.left() + painted.band.0).as_f32(),
                            (line.bounds.left() + painted.band.1).as_f32(),
                            line.bounds.top().as_f32(),
                            line.bounds.bottom().as_f32(),
                        ))
                    })
                    .collect::<Vec<_>>()
            })
        })
        .unwrap()
}

/// Click the middle of a painted band: the gesture a GM's finger makes.
fn click_band(cx: &mut VisualTestContext, band: &(String, f32, f32, f32, f32)) {
    cx.simulate_click(
        gpui::point(
            gpui::px((band.1 + band.2) / 2.0),
            gpui::px((band.3 + band.4) / 2.0),
        ),
        gpui::Modifiers::default(),
    );
}

/// Right-click the middle of a painted band: the wind-back gesture.
fn right_click_band(cx: &mut VisualTestContext, band: &(String, f32, f32, f32, f32)) {
    cx.simulate_mouse_down(
        gpui::point(
            gpui::px((band.1 + band.2) / 2.0),
            gpui::px((band.3 + band.4) / 2.0),
        ),
        gpui::MouseButton::Right,
        gpui::Modifiers::default(),
    );
}

fn status(window: &WindowHandle<Workspace>, cx: &mut VisualTestContext) -> String {
    window.update(cx, |ws, _window, _cx| ws.status()).unwrap()
}

/// The bar paints after the number row and the hint after the cue header — the
/// claim is the frame's, not the scan's.
#[gpui::test]
fn the_frame_paints_the_bar_and_the_hint(cx: &mut TestAppContext) {
    let (_dir, window) = opened(cx, SCENE);
    let mut vcx = VisualTestContext::from_window(window.into(), cx);
    let bands = gm_bands(&window, &mut vcx);
    let kinds: Vec<&str> = bands.iter().map(|(kind, ..)| kind.as_str()).collect();
    assert_eq!(
        kinds,
        ["cue", "counter"],
        "the cue header and the number row each carry their readout"
    );
    for band in &bands {
        assert!(
            band.2 > band.1,
            "the {band:?} band has width — a zero-width band is an affordance nobody can click"
        );
    }
}

/// EDGE-C2: two number rows in one box is ambiguous, and neither row gets a bar
/// or a click. No affordance beats a wrong affordance.
#[gpui::test]
fn an_ambiguous_counter_paints_no_bar(cx: &mut TestAppContext) {
    let (_dir, window) = opened(cx, "> [!counter] clock\n> 4 / 5\n> 2 / 9\n");
    let mut vcx = VisualTestContext::from_window(window.into(), cx);
    assert!(
        gm_bands(&window, &mut vcx)
            .iter()
            .all(|(kind, ..)| kind != "counter"),
        "the ambiguous box paints no bar on either row"
    );
}

/// EDGE-C7: a cue before any heading is unanchored, and the app invents no hint.
#[gpui::test]
fn an_unanchored_cue_paints_no_hint(cx: &mut TestAppContext) {
    let (_dir, window) = opened(cx, "> [!cue] Overture\n\n# Act I\n");
    let mut vcx = VisualTestContext::from_window(window.into(), cx);
    assert!(
        gm_bands(&window, &mut vcx)
            .iter()
            .all(|(kind, ..)| kind != "cue"),
        "nothing above the cue to anchor it to, so nothing beside it"
    );
}

/// A counter written inside a code fence is a snippet line, not a box — the same
/// rule the dice readout already rides.
#[gpui::test]
fn a_counter_inside_a_fence_is_a_snippet(cx: &mut TestAppContext) {
    let (_dir, window) = opened(cx, "```\n> [!counter] clock\n> 4 / 5\n```\n");
    let mut vcx = VisualTestContext::from_window(window.into(), cx);
    assert!(
        gm_bands(&window, &mut vcx).is_empty(),
        "a fenced block's rows are code"
    );
}

/// The click the ruling is about: the tick splices the number the bar stood on,
/// in place, as plain text, and the status line says the move.
#[gpui::test]
fn clicking_the_bar_ticks_the_number_in_place(cx: &mut TestAppContext) {
    let (_dir, window) = opened(cx, SCENE);
    let mut vcx = VisualTestContext::from_window(window.into(), cx);
    let band = gm_bands(&window, &mut vcx)
        .into_iter()
        .find(|(kind, ..)| kind == "counter")
        .expect("the counter painted its bar");
    click_band(&mut vcx, &band);
    let text = window
        .update(&mut vcx, |ws, _w, cx| ws.buffer_text(cx))
        .unwrap();
    assert!(
        text.contains("> 5 / 5"),
        "the number moved in the buffer: {text}"
    );
    assert_eq!(
        status(&window, &mut vcx),
        "Unmaking clock: 4 → 5",
        "the receipt names the counter and the move"
    );
}

/// The ruling's own test, verbatim: two counters, `4 / 5` and `4 / 9`; tick the
/// second; the first is byte-identical. This is the bug class the identity-based
/// payload exists to kill — a text search would not know which `4` to move.
#[gpui::test]
fn ticking_one_counter_leaves_the_other_byte_identical(cx: &mut TestAppContext) {
    let (_dir, window) = opened(
        cx,
        "> [!counter] clock\n> 4 / 5\n\n> [!counter] doom\n> 4 / 9\n",
    );
    let mut vcx = VisualTestContext::from_window(window.into(), cx);
    let before = window
        .update(&mut vcx, |ws, _w, cx| ws.buffer_text(cx))
        .unwrap();
    let band = gm_bands(&window, &mut vcx)
        .into_iter()
        .filter(|(kind, ..)| kind == "counter")
        .nth(1)
        .expect("two counters painted, the second is the doom clock");
    click_band(&mut vcx, &band);
    let after = window
        .update(&mut vcx, |ws, _w, cx| ws.buffer_text(cx))
        .unwrap();
    assert!(
        after.contains("> 4 / 5"),
        "the clock's row did not move: {after}"
    );
    assert!(after.contains("> 5 / 9"), "the doom row ticked: {after}");
    assert_ne!(before, after, "and the buffer did change");
}

/// EDGE-C5: one `u` returns the number. The tick is one undo group.
#[gpui::test]
fn one_undo_returns_the_number(cx: &mut TestAppContext) {
    let (_dir, window) = opened(cx, SCENE);
    let mut vcx = VisualTestContext::from_window(window.into(), cx);
    let band = gm_bands(&window, &mut vcx)
        .into_iter()
        .find(|(kind, ..)| kind == "counter")
        .expect("the counter painted its bar");
    click_band(&mut vcx, &band);
    vcx.simulate_keystrokes("u");
    let text = window
        .update(&mut vcx, |ws, _w, cx| ws.buffer_text(cx))
        .unwrap();
    assert!(
        text.contains("> 4 / 5"),
        "one u took the whole tick back: {text}"
    );
}

/// Ruling B: the tick stops at the maximum — past full the bar would lie — and the
/// refusal is said, with the way out named.
#[gpui::test]
fn a_tick_stops_at_the_maximum(cx: &mut TestAppContext) {
    let (_dir, window) = opened(cx, "> [!counter] clock\n> 5 / 5\n");
    let mut vcx = VisualTestContext::from_window(window.into(), cx);
    let band = gm_bands(&window, &mut vcx)
        .into_iter()
        .find(|(kind, ..)| kind == "counter")
        .expect("a full bar still paints (it says full)");
    click_band(&mut vcx, &band);
    let text = window
        .update(&mut vcx, |ws, _w, cx| ws.buffer_text(cx))
        .unwrap();
    assert!(text.contains("> 5 / 5"), "the number did not move: {text}");
    assert_eq!(
        status(&window, &mut vcx),
        "clock is full — edit the number to wind it back",
        "the refusal says why and names the way out"
    );
}

/// Rulings G and H: the cue's click hands the title bytes to the clipboard, raw,
/// and the status line receipts it.
#[gpui::test]
fn clicking_the_cue_copies_the_track_name(cx: &mut TestAppContext) {
    let (_dir, window) = opened(cx, SCENE);
    let mut vcx = VisualTestContext::from_window(window.into(), cx);
    let band = gm_bands(&window, &mut vcx)
        .into_iter()
        .find(|(kind, ..)| kind == "cue")
        .expect("the cue painted its hint");
    click_band(&mut vcx, &band);
    assert_eq!(
        vcx.read_from_clipboard()
            .and_then(|item| item.text())
            .as_deref(),
        Some("The Apotheosis"),
        "the title bytes, raw"
    );
    assert_eq!(status(&window, &mut vcx), "copied The Apotheosis");
}

/// Ruling I: the click is about the chip, not about where to type. The caret stays
/// where it was — the fold marker's precedent, kept. The caret's **row** is the
/// oracle: the battery (2026-12-06) caught the first version comparing buffer
/// text, which reads the same whether the caret moved or not.
#[gpui::test]
fn a_chip_click_leaves_the_caret_where_it_was(cx: &mut TestAppContext) {
    let (_dir, window) = opened(cx, SCENE);
    let mut vcx = VisualTestContext::from_window(window.into(), cx);
    vcx.simulate_keystrokes("g g");
    let before = window
        .update(&mut vcx, |ws, _w, cx| ws.cursor_position(cx))
        .unwrap();
    assert_eq!(before.0, 0, "the caret starts on the heading row");
    let band = gm_bands(&window, &mut vcx)
        .into_iter()
        .find(|(kind, ..)| kind == "cue")
        .expect("the cue painted its hint");
    click_band(&mut vcx, &band);
    let after = window
        .update(&mut vcx, |ws, _w, cx| ws.cursor_position(cx))
        .unwrap();
    assert_eq!(before, after, "the caret did not move to the chip's row");
}

// ---------------------------------------------------------------------------
// M4: chips inside an embed (chips-plan EDGE-C11/C12).
//
// A phantom row is a picture of another note's row, so the chip on it answers
// across notes: the payload names the note, the row, and the digits' columns,
// and the window resolves that through the registry — materialising a tab if
// none shows the note, because a tick is unsaved work and unsaved work always
// has a visible home (ruling Q1). Inside the entered block the note is already
// under the caret, and the host's click machinery applies one buffer over.
// ---------------------------------------------------------------------------

const HOST: &str = "before\n![[clock]]\nafter\n";
const CLOCK: &str = "# Act\n\n> [!cue] The Apotheosis\n\n> [!counter] Unmaking clock\n> 4 / 5\n";

/// A note this window holds: its text and its dirty flag.
fn note_state(
    window: &WindowHandle<Workspace>,
    cx: &mut VisualTestContext,
    name: &str,
) -> (String, bool) {
    window
        .update(cx, |ws, _window, _cx| ws.note_state(name))
        .unwrap()
        .unwrap_or_default()
}

/// The session-linked bands the last frame painted **on phantom rows**: kind, the
/// band's window-pixel edges, and the row's top and bottom. These are the records
/// the click reads for a view embed's rows.
fn phantom_gm_bands(
    window: &WindowHandle<Workspace>,
    cx: &mut VisualTestContext,
) -> Vec<(String, f32, f32, f32, f32)> {
    window
        .update(cx, |ws, _window, cx| {
            ws.editor().unwrap().read_with(cx, |editor, _cx| {
                editor
                    .phantom_hits
                    .borrow()
                    .iter()
                    .filter_map(|hit| {
                        let band = hit.gm.as_ref()?;
                        let kind = match band.action {
                            crate::line::GmAction::Copy { .. } => "cue",
                            crate::line::GmAction::Tick { .. } => "counter",
                        };
                        Some((
                            kind.to_string(),
                            (hit.bounds.left() + band.band.0).as_f32(),
                            (hit.bounds.left() + band.band.1).as_f32(),
                            hit.bounds.top().as_f32(),
                            hit.bounds.bottom().as_f32(),
                        ))
                    })
                    .collect::<Vec<_>>()
            })
        })
        .unwrap()
}

/// A counter ticked on a **view embed's** row edits the source note, not the
/// host: the host's bytes stay exactly as they were, the source note moves, and
/// the source gets a tab whose dot is lit (ruling Q1 — the tick is unsaved work
/// and unsaved work has a visible home).
#[gpui::test]
fn ticking_a_counter_on_a_view_embed_edits_the_source_note(cx: &mut TestAppContext) {
    let (_dir, window) = vault_with(cx, &[("host.md", HOST), ("clock.md", CLOCK)]);
    let mut cx = VisualTestContext::from_window(window.into(), cx);
    show_at(&mut cx, &window, "host.md");
    let band = phantom_gm_bands(&window, &mut cx)
        .into_iter()
        .find(|(kind, ..)| kind == "counter")
        .expect("the embedded counter painted its bar");
    click_band(&mut cx, &band);
    let (clock_text, clock_dirty) = note_state(&window, &mut cx, "clock");
    assert!(
        clock_text.contains("> 5 / 5"),
        "the tick landed in the source note: {clock_text}"
    );
    let host_text = window
        .update(&mut cx, |ws, _w, cx| ws.buffer_text(cx))
        .unwrap();
    assert_eq!(
        host_text, HOST,
        "the host's bytes are untouched — the embed line is not the clock"
    );
    assert!(clock_dirty, "the tick is unsaved work in the source note");
    let has_tab = window
        .update(&mut cx, |ws, _w, _cx| {
            ws.tab_for_path_anywhere(&PathBuf::from("clock.md"))
                .is_some()
        })
        .unwrap();
    assert!(
        has_tab,
        "the source note got a tab to light its dot on (Q1)"
    );
    assert_eq!(
        status(&window, &mut cx),
        "Unmaking clock: 4 → 5",
        "the receipt names the counter and the move"
    );
}

/// The cue's copy works across the embed boundary too: the clipboard needs no
/// buffer, so the editor answers it in place and the receipt rides the status line.
#[gpui::test]
fn clicking_a_cue_on_a_view_embed_copies_the_track_name(cx: &mut TestAppContext) {
    let (_dir, window) = vault_with(cx, &[("host.md", HOST), ("clock.md", CLOCK)]);
    let mut cx = VisualTestContext::from_window(window.into(), cx);
    show_at(&mut cx, &window, "host.md");
    let band = phantom_gm_bands(&window, &mut cx)
        .into_iter()
        .find(|(kind, ..)| kind == "cue")
        .expect("the embedded cue painted its hint");
    click_band(&mut cx, &band);
    assert_eq!(
        cx.read_from_clipboard()
            .and_then(|item| item.text())
            .as_deref(),
        Some("The Apotheosis"),
        "the title bytes, raw, from a row that is only a picture"
    );
    assert_eq!(status(&window, &mut cx), "copied The Apotheosis");
}

/// The band is the chip's, not the row's: a click on the same embedded row
/// **outside** the painted band is the row's ordinary answer — stepping into the
/// embed — and the number stays where it was. (The falsification battery named
/// this gap 2026-12-06: dropping the band's x-range check survived every other
/// test, because each of them clicks the band itself.)
#[gpui::test]
fn a_click_on_an_embedded_row_outside_the_band_enters_instead(cx: &mut TestAppContext) {
    let (_dir, window) = vault_with(cx, &[("host.md", HOST), ("clock.md", CLOCK)]);
    let mut cx = VisualTestContext::from_window(window.into(), cx);
    show_at(&mut cx, &window, "host.md");
    // The counter's number row is `clock.md:5` — the sixth body row the embed paints.
    let row = window
        .update(&mut cx, |ws, _w, cx| ws.phantom_rows(cx))
        .unwrap()
        .into_iter()
        .find(|(what, ..)| what.ends_with(":5"))
        .expect("the number row is painted");
    let (_, left, top, bottom) = row;
    cx.simulate_click(
        gpui::point(gpui::px(left + 4.0), gpui::px((top + bottom) / 2.0)),
        gpui::Modifiers::default(),
    );
    assert_eq!(
        window
            .update(&mut cx, |ws, _w, cx| ws.embed_badge(cx))
            .unwrap_or_default(),
        "in ![[clock]]",
        "the row answers with the embed, not the tick"
    );
    let (clock_text, _) = note_state(&window, &mut cx, "clock");
    assert!(
        clock_text.contains("> 4 / 5"),
        "the number did not move: {clock_text}"
    );
}

/// EDGE-C12: inside the entered block the note is under the caret, so the chip's
/// ranges are this buffer's bytes and the host's click machinery applies verbatim.
/// The caret stays in the block (ruling I), and the caret-follows dirty rule means
/// the embedded note is dirty through the ordinary bookkeeping.
#[gpui::test]
fn ticking_inside_the_entered_block_edits_the_embed_buffer(cx: &mut TestAppContext) {
    let (_dir, window) = vault_with(cx, &[("host.md", HOST), ("clock.md", CLOCK)]);
    let mut cx = VisualTestContext::from_window(window.into(), cx);
    show_at(&mut cx, &window, "host.md");
    // Step into the embed the way the keyboard does it: caret onto the embed row,
    // `ctrl-]` through the seam.
    cx.simulate_keystrokes("j ctrl-]");
    assert_eq!(
        window
            .update(&mut cx, |ws, _w, cx| ws.embed_badge(cx))
            .unwrap_or_default(),
        "in ![[clock]]",
        "the caret is inside the block"
    );
    // The entered block's rows are line elements over the embedded buffer; their
    // readouts land in `embed_hits`, the same record the click reads.
    let band = window
        .update(&mut cx, |ws, _w, cx| {
            ws.editor().unwrap().read_with(cx, |editor, _cx| {
                editor
                    .embed_hits
                    .iter()
                    .filter_map(|line| {
                        let painted = line.gm.as_ref()?;
                        let kind = match &painted.chip {
                            crate::line::GmChip::Cue(_) => "cue",
                            crate::line::GmChip::Counter(_) => "counter",
                        };
                        Some((
                            kind.to_string(),
                            (line.bounds.left() + painted.band.0).as_f32(),
                            (line.bounds.left() + painted.band.1).as_f32(),
                            line.bounds.top().as_f32(),
                            line.bounds.bottom().as_f32(),
                        ))
                    })
                    .collect::<Vec<_>>()
            })
        })
        .unwrap()
        .into_iter()
        .find(|(kind, ..)| kind == "counter")
        .expect("the entered block's counter painted its bar");
    click_band(&mut cx, &band);
    let (clock_text, clock_dirty) = note_state(&window, &mut cx, "clock");
    assert!(
        clock_text.contains("> 5 / 5"),
        "the tick spliced the embedded buffer: {clock_text}"
    );
    let host_text = window
        .update(&mut cx, |ws, _w, cx| ws.buffer_text(cx))
        .unwrap();
    assert_eq!(host_text, HOST, "the host's bytes are untouched");
    assert!(
        clock_dirty,
        "the caret-follows rule dirtied the embedded note"
    );
    assert_eq!(
        status(&window, &mut cx),
        "Unmaking clock: 4 → 5",
        "the receipt came back through the host's subscription"
    );
}

/// Right-click walks the counter backwards (user ask, 2026-12-07, widening
/// ruling B): the number moves in place, one undo group, and the receipt reads
/// the same way the tick's does.
#[gpui::test]
fn right_clicking_the_bar_winds_the_number_back(cx: &mut TestAppContext) {
    let (_dir, window) = opened(cx, SCENE);
    let mut vcx = VisualTestContext::from_window(window.into(), cx);
    let band = gm_bands(&window, &mut vcx)
        .into_iter()
        .find(|(kind, ..)| kind == "counter")
        .expect("the counter painted its bar");
    right_click_band(&mut vcx, &band);
    let text = window
        .update(&mut vcx, |ws, _w, cx| ws.buffer_text(cx))
        .unwrap();
    assert!(
        text.contains("> 3 / 5"),
        "the number moved down in the buffer: {text}"
    );
    assert_eq!(
        status(&window, &mut vcx),
        "Unmaking clock: 4 → 3",
        "the receipt names the counter and the move"
    );
}

/// Winding back stops at zero: below zero the number is a different grammar than
/// the scan reads, so going further is editing the text. The refusal is said.
#[gpui::test]
fn right_clicking_an_empty_counter_says_so_and_edits_nothing(cx: &mut TestAppContext) {
    let (_dir, window) = opened(cx, "> [!counter] clock\n> 0 / 5\n");
    let mut vcx = VisualTestContext::from_window(window.into(), cx);
    let band = gm_bands(&window, &mut vcx)
        .into_iter()
        .find(|(kind, ..)| kind == "counter")
        .expect("the counter painted its bar");
    right_click_band(&mut vcx, &band);
    let text = window
        .update(&mut vcx, |ws, _w, cx| ws.buffer_text(cx))
        .unwrap();
    assert!(text.contains("> 0 / 5"), "the number stayed put: {text}");
    assert_eq!(
        status(&window, &mut vcx),
        "clock is empty — edit the number to wind it up",
        "the refusal is said, not swallowed"
    );
}

/// The right button answers only the counter. On a cue band it stays silent —
/// copying is a left-hand gesture — and the click is consumed there, so it never
/// reads as a click on the row behind the hint.
#[gpui::test]
fn right_clicking_a_cue_band_does_nothing(cx: &mut TestAppContext) {
    let (_dir, window) = opened(cx, SCENE);
    let mut vcx = VisualTestContext::from_window(window.into(), cx);
    let band = gm_bands(&window, &mut vcx)
        .into_iter()
        .find(|(kind, ..)| kind == "cue")
        .expect("the cue painted its hint");
    right_click_band(&mut vcx, &band);
    assert!(
        vcx.read_from_clipboard().is_none(),
        "the right button copied nothing"
    );
    assert_ne!(status(&window, &mut vcx), "copied The Apotheosis");
}

/// Ruling G′ (2026-12-07): when the box carries a body — a parked song link —
/// the click hands the body to the clipboard, not the title. The receipt still
/// names the cue by its title, because a URL is a poor thing to read back.
#[gpui::test]
fn clicking_a_cue_copies_the_body_link_when_the_body_has_one(cx: &mut TestAppContext) {
    let (_dir, window) = opened(
        cx,
        "# Act I\n\n## The Fall\n\n> [!cue] The Apotheosis\n> https://music.youtube.com/watch?v=x\n",
    );
    let mut vcx = VisualTestContext::from_window(window.into(), cx);
    let band = gm_bands(&window, &mut vcx)
        .into_iter()
        .find(|(kind, ..)| kind == "cue")
        .expect("the cue painted its hint");
    click_band(&mut vcx, &band);
    assert_eq!(
        vcx.read_from_clipboard()
            .and_then(|item| item.text())
            .as_deref(),
        Some("https://music.youtube.com/watch?v=x"),
        "the link the GM parked inside the box"
    );
    assert_eq!(status(&window, &mut vcx), "copied The Apotheosis");
}

/// The hand appears over the painted bands — the same paint records the click
/// reads, so the promise and the answer cannot drift apart — and leaves when the
/// pointer does.
#[gpui::test]
fn the_hand_appears_over_the_bands(cx: &mut TestAppContext) {
    let (_dir, window) = opened(cx, SCENE);
    let mut vcx = VisualTestContext::from_window(window.into(), cx);
    let bands = gm_bands(&window, &mut vcx);
    for (kind, l, r, t, b) in &bands {
        vcx.simulate_mouse_move(
            gpui::point(gpui::px((*l + *r) / 2.0), gpui::px((*t + *b) / 2.0)),
            None,
            gpui::Modifiers::default(),
        );
        assert_eq!(
            window
                .update(&mut vcx, |ws, _w, cx| ws.cursor_style(cx))
                .unwrap(),
            "hand",
            "the pointer over the {kind} band stayed a caret"
        );
    }
    // Off the bands: the pointer returns to a caret, or the note stops reading
    // as text the moment a chip exists. Below the last band's row, inside the
    // window — the queries test's precedent for "away from everything".
    let last = bands.iter().fold(0f32, |low, band| low.max(band.4));
    vcx.simulate_mouse_move(
        gpui::point(gpui::px(bands[0].1 + 5.0), gpui::px(last + 30.0)),
        None,
        gpui::Modifiers::default(),
    );
    assert_eq!(
        window
            .update(&mut vcx, |ws, _w, cx| ws.cursor_style(cx))
            .unwrap(),
        "ibeam",
        "the pointer away from the bands kept the hand"
    );
}

/// The right button reaches across the embed boundary the same way the left one
/// does (EDGE-C11): the payload names the source note, and the wind-back edits
/// that note's buffer through the registry.
#[gpui::test]
fn right_clicking_a_counter_on_a_view_embed_winds_the_source_note_back(cx: &mut TestAppContext) {
    let (_dir, window) = vault_with(cx, &[("host.md", HOST), ("clock.md", CLOCK)]);
    let mut cx = VisualTestContext::from_window(window.into(), cx);
    show_at(&mut cx, &window, "host.md");
    let band = phantom_gm_bands(&window, &mut cx)
        .into_iter()
        .find(|(kind, ..)| kind == "counter")
        .expect("the embedded counter painted its bar");
    right_click_band(&mut cx, &band);
    let (clock_text, dirty) = note_state(&window, &mut cx, "clock");
    assert!(
        clock_text.contains("> 3 / 5"),
        "the source note's number moved down: {clock_text}"
    );
    assert!(
        dirty,
        "the source note is dirty through the ordinary bookkeeping"
    );
    assert_eq!(
        status(&window, &mut cx),
        "Unmaking clock: 4 → 3",
        "the receipt came back through the host's subscription"
    );
}
