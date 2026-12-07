//! The pointer and the keyboard: hover, drag, click, zoom, pan, and picking a
/// node to open (roadmap P3.4 Task 7).
use super::*;

// ----- Task 7: the pointer and the keyboard --------------------------------
// ----- Task 7: the pointer and the keyboard --------------------------------

/// The slot that stands for `note`, and where its dot is on screen. A test needs the
/// slot because the index renumbers its nodes on every rebuild, so "the second node"
/// is not a thing a test may say.
fn node(
    cx: &mut VisualTestContext,
    window: &WindowHandle<Workspace>,
    note: &str,
) -> (usize, gpui::Point<gpui::Pixels>) {
    let paths = window
        .update(cx, |ws, _window, cx| ws.graph_paths(cx))
        .unwrap();
    let slot = paths
        .iter()
        .position(|path| path.as_deref() == Some(note))
        .unwrap_or_else(|| panic!("no node stands for {note}"));
    let at = window
        .update(cx, |ws, _window, cx| ws.graph_node_screen(slot, cx))
        .unwrap()
        .expect("the node is on screen");
    (slot, gpui::point(gpui::px(at[0]), gpui::px(at[1])))
}

/// The camera the canvas is painting with, as `(zoom, pan)`.
fn camera(cx: &mut VisualTestContext, window: &WindowHandle<Workspace>) -> (f32, [f32; 2]) {
    window
        .update(cx, |ws, _window, cx| ws.graph_camera(cx))
        .unwrap()
        .expect("the canvas has framed the graph")
}

/// Where the node in `slot` is painted, in window px. The way a test can ask which way
/// the *picture* moved rather than which way the camera's numbers moved.
fn screen_at(
    cx: &mut VisualTestContext,
    window: &WindowHandle<Workspace>,
    slot: usize,
) -> [f32; 2] {
    window
        .update(cx, |ws, _window, cx| ws.graph_node_screen(slot, cx))
        .unwrap()
        .expect("the node is on screen")
}

/// The button goes down at `at`.
fn press(cx: &mut VisualTestContext, at: gpui::Point<gpui::Pixels>) {
    cx.simulate_mouse_down(at, gpui::MouseButton::Left, gpui::Modifiers::default());
}

/// The button comes up at `at`, with whatever modifiers the user is holding.
fn release(cx: &mut VisualTestContext, at: gpui::Point<gpui::Pixels>, modifiers: gpui::Modifiers) {
    cx.simulate_mouse_up(at, gpui::MouseButton::Left, modifiers);
}

/// The pointer moves, with or without the button held.
fn pointer(cx: &mut VisualTestContext, at: gpui::Point<gpui::Pixels>, held: bool) {
    cx.simulate_mouse_move(
        at,
        held.then_some(gpui::MouseButton::Left),
        gpui::Modifiers::default(),
    );
}

/// The middle button goes down at `at`. It is the pan button, so unlike the left one it
/// does not care what is under it.
fn press_middle(cx: &mut VisualTestContext, at: gpui::Point<gpui::Pixels>) {
    cx.simulate_mouse_down(at, gpui::MouseButton::Middle, gpui::Modifiers::default());
}

/// The pointer moves with the middle button held.
fn pointer_middle(cx: &mut VisualTestContext, at: gpui::Point<gpui::Pixels>) {
    cx.simulate_mouse_move(
        at,
        Some(gpui::MouseButton::Middle),
        gpui::Modifiers::default(),
    );
}

/// The middle button comes up at `at`.
fn release_middle(cx: &mut VisualTestContext, at: gpui::Point<gpui::Pixels>) {
    cx.simulate_mouse_up(at, gpui::MouseButton::Middle, gpui::Modifiers::default());
}

/// The wheel, in lines. The view passes the delta through with its own sign, so a
/// positive `lines` zooms in; on a real device a downward wheel arrives as a negative
/// `delta.y` and zooms out. The harness synthesizes the event, so what these tests pin
/// is the mapping from delta to zoom, not which sign a backend chooses for a gesture.
fn wheel(cx: &mut VisualTestContext, at: gpui::Point<gpui::Pixels>, lines: f32) {
    cx.simulate_event(gpui::ScrollWheelEvent {
        position: at,
        delta: gpui::ScrollDelta::Lines(gpui::point(0.0, lines)),
        modifiers: gpui::Modifiers::default(),
        touch_phase: gpui::TouchPhase::Moved,
    });
}

/// The wheel zooms, and the point under the cursor stays under the cursor. That is the
/// whole reason a graph's zoom is anchored: a zoom about the middle of the canvas moves
/// the thing the user was reaching for off the screen.
#[gpui::test]
fn the_wheel_zooms_around_the_cursor(cx: &mut TestAppContext) {
    let (_dir, window, mut cx) = linked_vault(cx);
    cx.simulate_keystrokes("space g");
    paint(&mut cx, &window);

    let (_slot, at) = node(&mut cx, &window, "b.md");
    let (zoom, pan) = camera(&mut cx, &window);
    let cursor = [at.x.as_f32(), at.y.as_f32()];
    let before = shale_core::graph::geom::Camera::new(pan, zoom).to_world(cursor);

    wheel(&mut cx, at, 1.0);

    let (zoom_after, pan_after) = camera(&mut cx, &window);
    assert!(zoom_after > zoom, "a positive wheel delta zooms in");
    let after = shale_core::graph::geom::Camera::new(pan_after, zoom_after).to_world(cursor);
    for axis in 0..2 {
        assert!(
            (after[axis] - before[axis]).abs() < 0.01,
            "the world point under the cursor stayed put: {before:?} -> {after:?}"
        );
    }
}

/// Dragging the background moves the view by exactly the pointer's travel — and pins
/// nothing, because there was no node under the button.
#[gpui::test]
fn dragging_the_background_moves_the_view(cx: &mut TestAppContext) {
    let (_dir, window, mut cx) = linked_vault(cx);
    cx.simulate_keystrokes("space g");
    paint(&mut cx, &window);

    // A point in the middle of the canvas that no node is on: the graph is five dots
    // and the canvas is a few hundred px across.
    let canvas = window
        .update(&mut cx, |ws, _window, cx| ws.graph_canvas(cx))
        .unwrap()
        .expect("the canvas has been laid out");
    let at = gpui::point(
        gpui::px(canvas[0] + canvas[2] * 0.05),
        gpui::px(canvas[1] + canvas[3] * 0.05),
    );
    let (_zoom, pan) = camera(&mut cx, &window);

    press(&mut cx, at);
    pointer(
        &mut cx,
        gpui::point(at.x + gpui::px(40.0), at.y + gpui::px(25.0)),
        true,
    );

    let (_, pan_after) = camera(&mut cx, &window);
    assert!(
        (pan_after[0] - pan[0] - 40.0).abs() < 0.01 && (pan_after[1] - pan[1] - 25.0).abs() < 0.01,
        "the view followed the pointer: {pan:?} -> {pan_after:?}"
    );
    assert!(
        window
            .update(&mut cx, |ws, _window, _cx| ws.graph_pinned())
            .unwrap()
            .iter()
            .all(|pinned| !pinned),
        "a background drag pins no node"
    );
}

/// The middle button pans the picture from anywhere, including straight on top of a
/// node, where the left button would grab and pin that node instead. It moves the view
/// exactly as a background drag does — the picture follows the pointer — and a click of
/// it opens nothing.
#[gpui::test]
fn the_middle_button_pans_from_anywhere(cx: &mut TestAppContext) {
    let (_dir, window, mut cx) = linked_vault(cx);
    cx.simulate_keystrokes("space g");
    paint(&mut cx, &window);

    // Deliberately aimed at a node: the whole point of the middle button is that it
    // does not care what is under it.
    let (_slot, at) = node(&mut cx, &window, "a.md");
    let (_, pan) = camera(&mut cx, &window);

    press_middle(&mut cx, at);
    let moved = gpui::point(at.x + gpui::px(40.0), at.y + gpui::px(25.0));
    pointer_middle(&mut cx, moved);
    release_middle(&mut cx, moved);

    let (_, pan_after) = camera(&mut cx, &window);
    assert!(
        (pan_after[0] - pan[0] - 40.0).abs() < 0.01 && (pan_after[1] - pan[1] - 25.0).abs() < 0.01,
        "the picture followed the pointer: {pan:?} -> {pan_after:?}"
    );
    assert!(
        window
            .update(&mut cx, |ws, _window, _cx| ws.graph_pinned())
            .unwrap()
            .iter()
            .all(|pinned| !pinned),
        "a middle drag pins no node, even though it started on one"
    );
    assert!(
        graph(&window, &mut cx),
        "and a click of the middle button opens nothing: {:?}",
        tabs(&window, &mut cx)
    );
}

/// Dragging a node moves that node and pins it while the button is held — an unpinned
/// node is fought by every force in the layout, and the pointer would lose — and letting
/// go hands it back to the forces.
#[gpui::test]
fn dragging_a_node_moves_it_and_letting_go_unpins_it(cx: &mut TestAppContext) {
    let (_dir, window, mut cx) = linked_vault(cx);
    cx.simulate_keystrokes("space g");
    paint(&mut cx, &window);

    let (slot, at) = node(&mut cx, &window, "b.md");
    let (zoom, _) = camera(&mut cx, &window);
    let before = sim_positions(&mut cx, &window)[slot];

    press(&mut cx, at);
    let moved = gpui::point(at.x + gpui::px(60.0), at.y - gpui::px(20.0));
    pointer(&mut cx, moved, true);

    assert!(
        window
            .update(&mut cx, |ws, _window, _cx| ws.graph_pinned())
            .unwrap()[slot],
        "the dragged node is held against the forces"
    );
    let during = sim_positions(&mut cx, &window)[slot];
    // The pointer asked for 60 px right and 20 up, which is that much divided by the
    // zoom in world units. The node may not have caught up with the cursor in one tick,
    // but it went the way it was told and most of the way there.
    let wanted = [60.0 / zoom, -20.0 / zoom];
    let gone = [during[0] - before[0], during[1] - before[1]];
    assert!(
        gone[0] * wanted[0] > 0.0 && gone[1] * wanted[1] > 0.0,
        "the node moved the way the pointer did: {before:?} -> {during:?}"
    );
    let travelled = (gone[0] * gone[0] + gone[1] * gone[1]).sqrt();
    let asked = (wanted[0] * wanted[0] + wanted[1] * wanted[1]).sqrt();
    assert!(
        travelled > asked * 0.5,
        "and most of the way: {travelled} of {asked}"
    );

    release(&mut cx, moved, gpui::Modifiers::default());
    assert!(
        !window
            .update(&mut cx, |ws, _window, _cx| ws.graph_pinned())
            .unwrap()[slot],
        "letting go hands the node back to the forces"
    );
}

/// A shift-drag leaves the node where the user put it: pinning is how a graph gets
/// arranged by hand, and it is the one thing the plain drag deliberately does not do.
#[gpui::test]
fn a_shift_drag_leaves_a_node_pinned(cx: &mut TestAppContext) {
    let (_dir, window, mut cx) = linked_vault(cx);
    cx.simulate_keystrokes("space g");
    paint(&mut cx, &window);

    let (slot, at) = node(&mut cx, &window, "b.md");
    let modifiers = gpui::Modifiers {
        shift: true,
        ..Default::default()
    };

    press(&mut cx, at);
    let moved = gpui::point(at.x + gpui::px(50.0), at.y + gpui::px(10.0));
    pointer(&mut cx, moved, true);
    release(&mut cx, moved, modifiers);

    assert!(
        window
            .update(&mut cx, |ws, _window, _cx| ws.graph_pinned())
            .unwrap()[slot],
        "shift means leave it there"
    );
}

/// A click on a node opens the note it stands for — the graph's reason to exist as a
/// navigation surface rather than a picture.
#[gpui::test]
fn clicking_a_node_opens_its_note(cx: &mut TestAppContext) {
    let (_dir, window, mut cx) = linked_vault(cx);
    cx.simulate_keystrokes("space g");
    paint(&mut cx, &window);
    assert!(graph(&window, &mut cx), "the graph is on screen");

    let (_, at) = node(&mut cx, &window, "b.md");
    cx.simulate_click(at, gpui::Modifiers::default());

    assert!(
        tabs(&window, &mut cx)
            .iter()
            .any(|(label, _)| label == "b.md"),
        "the note the node stands for is open: {:?}",
        tabs(&window, &mut cx)
    );
    assert!(
        !graph(&window, &mut cx),
        "and the frame moved to it, rather than the graph tab becoming a note"
    );
}

/// The graph is a stop on the jump chain: a click on a node opens a note, and
/// `ctrl-o` comes back to the graph instead of reporting "no older jump". `ctrl-i`
/// then walks forward to the note again, along the same path.
#[gpui::test]
fn the_graph_is_a_stop_on_the_jump_chain(cx: &mut TestAppContext) {
    let (_dir, window, mut cx) = linked_vault(cx);
    cx.simulate_keystrokes("space g");
    paint(&mut cx, &window);

    let (_slot, at) = node(&mut cx, &window, "b.md");
    press(&mut cx, at);
    release(&mut cx, at, gpui::Modifiers::default());
    // The click moved the frame to the note, and the keyboard follows one frame later.
    // `repaint`, not `paint`: the click's tab change left the graph view out of the
    // tree, so a keystroke pressed before the keyboard has moved goes nowhere.
    repaint(&mut cx);
    assert!(
        !graph(&window, &mut cx)
            && tabs(&window, &mut cx)
                .iter()
                .any(|(label, _)| label == "b.md"),
        "the click opened the note: {:?}",
        tabs(&window, &mut cx)
    );

    cx.simulate_keystrokes("ctrl-o");
    assert!(
        graph(&window, &mut cx),
        "`ctrl-o` came back to the graph: {:?}",
        tabs(&window, &mut cx)
    );
    assert_eq!(
        window
            .update(&mut cx, |ws, _window, _cx| ws.jump_lens())
            .unwrap(),
        // `space g` left a.md on the chain too (2026-12-07): the gestures that
        // move the frame are jumps, so a.md waits behind the graph.
        (1, 1),
        "and the note went onto the forward half, where `ctrl-i` reads it"
    );

    // The frame moved to the graph, and the keyboard follows it a frame later: without
    // this the `ctrl-i` below is pressed against the note editor that just left the
    // tree, and vim's own `ctrl-i` swallows it.
    repaint(&mut cx);
    cx.simulate_keystrokes("ctrl-i");
    assert!(
        !graph(&window, &mut cx)
            && tabs(&window, &mut cx)
                .iter()
                .any(|(label, _)| label == "b.md"),
        "`ctrl-i` walked forward to the note again: {:?}",
        tabs(&window, &mut cx)
    );
}

/// The chain the session file writes keeps the graph stop, so a restart does not
/// quietly lose the way back to the graph.
#[gpui::test]
fn a_session_keeps_the_graph_stop(cx: &mut TestAppContext) {
    let (_dir, window, mut cx) = linked_vault(cx);
    cx.simulate_keystrokes("space g");
    paint(&mut cx, &window);

    let (_slot, at) = node(&mut cx, &window, "b.md");
    press(&mut cx, at);
    release(&mut cx, at, gpui::Modifiers::default());

    let chain = window
        .update(&mut cx, |ws, _window, cx| ws.session_snapshot(cx))
        .unwrap()
        .jumps_back;
    assert!(
        chain.iter().any(|jump| jump.path.is_none()),
        "the graph is on the chain the session writes: {chain:?}"
    );
}

/// Every node is clickable exactly where it is drawn, including the ones on the
/// layout's own edge. Those are the interesting ones: framing the graph to fit puts the
/// extreme nodes at the bounds of the box the pointer's grid was built over, and the
/// screen→world round trip lands a hair outside it, which is how a node on the edge
/// ended up unhittable.
#[gpui::test]
fn every_node_is_hit_where_it_is_drawn(cx: &mut TestAppContext) {
    let (_dir, window, mut cx) = linked_vault(cx);
    cx.simulate_keystrokes("space g");
    paint(&mut cx, &window);

    for slot in 0..positions(&mut cx, &window).len() {
        let at = window
            .update(&mut cx, |ws, _window, cx| ws.graph_node_screen(slot, cx))
            .unwrap()
            .expect("the node is on screen");
        pointer(
            &mut cx,
            gpui::point(gpui::px(at[0]), gpui::px(at[1])),
            false,
        );
        assert_eq!(
            window
                .update(&mut cx, |ws, _window, cx| ws.graph_hover(cx))
                .unwrap(),
            Some(slot),
            "the pointer is on the dot that stands for {:?}",
            window
                .update(&mut cx, |ws, _window, cx| ws.graph_paths(cx))
                .unwrap()[slot]
        );
    }
}

/// The pointer's hover is the graph's "which one am I pointing at", and it lets go when
/// the pointer moves off the dot.
#[gpui::test]
fn the_pointer_hovers_the_node_it_is_over(cx: &mut TestAppContext) {
    let (_dir, window, mut cx) = linked_vault(cx);
    cx.simulate_keystrokes("space g");
    paint(&mut cx, &window);

    let (slot, at) = node(&mut cx, &window, "b.md");
    pointer(&mut cx, at, false);
    assert_eq!(
        window
            .update(&mut cx, |ws, _window, cx| ws.graph_hover(cx))
            .unwrap(),
        Some(slot),
        "the node under the pointer is the hovered one"
    );

    let canvas = window
        .update(&mut cx, |ws, _window, cx| ws.graph_canvas(cx))
        .unwrap()
        .unwrap();
    pointer(
        &mut cx,
        gpui::point(
            gpui::px(canvas[0] + canvas[2] * 0.05),
            gpui::px(canvas[1] + canvas[3] * 0.05),
        ),
        false,
    );
    assert_eq!(
        window
            .update(&mut cx, |ws, _window, cx| ws.graph_hover(cx))
            .unwrap(),
        None,
        "and it is not hovered once the pointer has moved away"
    );
}

/// The arrows move the **camera**, so the picture slides the other way: `right` takes the
/// view right and the notes go left under it, `up` takes it up and the notes go down.
/// One arrow is one step, shift is three. Dragging the background is the opposite, on
/// purpose — it grabs the picture; see `dragging_the_background_moves_the_view`.
#[gpui::test]
fn the_arrows_move_the_view(cx: &mut TestAppContext) {
    let (_dir, window, mut cx) = linked_vault(cx);
    cx.simulate_keystrokes("space g");
    paint(&mut cx, &window);

    let (slot, at) = node(&mut cx, &window, "a.md");
    let (_, pan) = camera(&mut cx, &window);

    cx.simulate_keystrokes("right");
    let (_, pan_one) = camera(&mut cx, &window);
    assert!(
        (pan_one[0] - pan[0] + crate::graph::PAN_STEP).abs() < 0.01,
        "one arrow is one step, and the camera goes right, not the picture: {pan:?} -> {pan_one:?}"
    );
    let on = screen_at(&mut cx, &window, slot);
    assert!(
        on[0] < at.x.as_f32(),
        "the picture slides left as the camera goes right: {:?} -> {on:?}",
        [at.x.as_f32(), at.y.as_f32()]
    );

    cx.simulate_keystrokes("shift-right");
    let (_, pan_fast) = camera(&mut cx, &window);
    assert!(
        (pan_fast[0] - pan_one[0] + crate::graph::PAN_STEP * crate::graph::PAN_FAST).abs() < 0.01,
        "shift is three steps: {pan_one:?} -> {pan_fast:?}"
    );

    cx.simulate_keystrokes("up");
    let (_, pan_up) = camera(&mut cx, &window);
    assert!(
        (pan_up[1] - pan_fast[1] - crate::graph::PAN_STEP).abs() < 0.01,
        "up moves the camera up, which is +pan in a y-down world: {pan_fast:?} -> {pan_up:?}"
    );
    let on = screen_at(&mut cx, &window, slot);
    assert!(
        on[1] > at.y.as_f32(),
        "and the picture slides down: {:?} -> {on:?}",
        [at.x.as_f32(), at.y.as_f32()]
    );
}

/// A click on a node hands the keyboard to the note it opened. The graph view was the
/// focused element and it is no longer on screen, so a window that left the keyboard
/// where it was would drop every keystroke after the click — and before this fix it kept
/// the graph view in the tree precisely so nothing was dropped, at the price of painting
/// it over the note.
#[gpui::test]
fn a_node_click_hands_the_keyboard_to_the_note(cx: &mut TestAppContext) {
    let (_dir, window, mut cx) = linked_vault(cx);
    cx.simulate_keystrokes("space g");
    paint(&mut cx, &window);

    let (_slot, at) = node(&mut cx, &window, "b.md");
    press(&mut cx, at);
    release(&mut cx, at, gpui::Modifiers::default());
    repaint(&mut cx);

    assert!(
        window
            .update(&mut cx, |ws, window, cx| ws.editor_is_focused(window, cx))
            .unwrap(),
        "the note the click opened holds the keyboard"
    );
    assert!(
        !graph(&window, &mut cx),
        "and the note is the tab on screen, not the graph"
    );
}

/// `hjkl` picks a node without the mouse. The vault here is nothing but notes, so
/// whichever one the cone search lands on has a note behind it, and the assertion can be
/// about the choice rather than about which node happened to be chosen.
#[gpui::test]
fn hjkl_picks_a_node_and_enter_opens_it(cx: &mut TestAppContext) {
    let (_dir, window) = vault_with(
        cx,
        &[
            ("a.md", "see [[b]]\n"),
            ("b.md", "back to [[a]] and over to [[c]]\n"),
            ("c.md", "and [[b]] again\n"),
        ],
    );
    let mut cx = VisualTestContext::from_window(window.into(), cx);
    show(&mut cx, &window, "a.md");
    cx.simulate_keystrokes("space g");
    paint(&mut cx, &window);

    assert_eq!(
        window
            .update(&mut cx, |ws, _window, cx| ws.graph_selected(cx))
            .unwrap(),
        None,
        "nothing is chosen before the user asks for one"
    );
    cx.simulate_keystrokes("l");
    let chosen = window
        .update(&mut cx, |ws, _window, cx| ws.graph_selected(cx))
        .unwrap();
    assert!(
        chosen.is_some_and(|slot| slot < 3),
        "`l` chooses one of the three nodes: {chosen:?}"
    );

    cx.simulate_keystrokes("enter");
    assert!(
        !graph(&window, &mut cx),
        "and `enter` moved the frame to that node's note"
    );
    let on_screen = tabs(&window, &mut cx)[marker(&window, &mut cx)].0.clone();
    assert!(
        on_screen.ends_with(".md"),
        "the tab on screen holds a note, not the graph: {on_screen}"
    );
}

/// A saved query is in the picture as itself: not a note, not a ghost, and counted
/// apart from both. It joins the picture on its own account (nobody has to link at it),
/// the embed that asks it is the edge, and `enter` opens the program the way it opens
/// a note — which is the graph agreeing with what the text, the link colour and `gd`
/// already say about `![[name]]`.
#[gpui::test]
fn a_saved_query_is_a_node_the_graph_can_open(cx: &mut TestAppContext) {
    let (_dir, window) = vault_with(
        cx,
        &[
            ("a.md", "facts: ![[Ratings]]\n"),
            ("queries/Ratings.shq", "SELECT name FROM notes;\n"),
        ],
    );
    let mut cx = VisualTestContext::from_window(window.into(), cx);
    show(&mut cx, &window, "a.md");
    cx.simulate_keystrokes("space g");
    paint(&mut cx, &window);

    assert_eq!(
        window
            .update(&mut cx, |ws, _window, cx| ws.graph_counts(cx))
            .unwrap(),
        Some(GraphSummary {
            notes: 1,
            queries: 1,
            ghosts: 0,
            tags: 0,
            links: 1,
        }),
        "the question is counted apart from the note that asked it"
    );

    let (_, at) = node(&mut cx, &window, "queries/Ratings.shq");
    pointer(&mut cx, at, false);
    cx.simulate_keystrokes("enter");

    assert!(
        tabs(&window, &mut cx)
            .iter()
            .any(|(label, _)| label == "queries/Ratings.shq"),
        "`enter` opened the program: {:?}",
        tabs(&window, &mut cx)
    );
}

/// `enter` opens the node the pointer is on, which is the keyboard's way to use what the
/// mouse found.
#[gpui::test]
fn enter_opens_the_hovered_node(cx: &mut TestAppContext) {
    let (_dir, window, mut cx) = linked_vault(cx);
    cx.simulate_keystrokes("space g");
    paint(&mut cx, &window);

    let (_, at) = node(&mut cx, &window, "b.md");
    pointer(&mut cx, at, false);
    cx.simulate_keystrokes("enter");

    assert!(
        tabs(&window, &mut cx)
            .iter()
            .any(|(label, _)| label == "b.md"),
        "the hovered node's note is open: {:?}",
        tabs(&window, &mut cx)
    );
}

/// `f` frames the whole graph again. The camera is the user's once they have moved it,
/// so `f` is the way back, and the way back is the same framing the tab started with.
#[gpui::test]
fn f_frames_the_whole_graph_again(cx: &mut TestAppContext) {
    let (_dir, window, mut cx) = linked_vault(cx);
    cx.simulate_keystrokes("space g");
    paint(&mut cx, &window);
    let (zoom, _) = camera(&mut cx, &window);

    let canvas = window
        .update(&mut cx, |ws, _window, cx| ws.graph_canvas(cx))
        .unwrap()
        .unwrap();
    let middle = gpui::point(
        gpui::px(canvas[0] + canvas[2] / 2.0),
        gpui::px(canvas[1] + canvas[3] / 2.0),
    );
    wheel(&mut cx, middle, 1.0);
    wheel(&mut cx, middle, 1.0);
    let (zoomed, _) = camera(&mut cx, &window);
    assert!(zoomed > zoom, "the wheel zoomed in");

    cx.simulate_keystrokes("f");
    for _ in 0..3 {
        cx.update(|window, cx| window.draw(cx).clear(cx));
    }
    let (refit, _) = camera(&mut cx, &window);
    assert!(
        (refit - zoom).abs() < 0.01,
        "`f` put the whole graph back in view: {zoom} -> {zoomed} -> {refit}"
    );
}

/// The beat is what makes a graph a moving picture rather than a snapshot: opening the
/// tab starts it, and it ends by itself once the layout has come to rest — which is the
/// idling rule, a settled graph must draw zero frames.
#[gpui::test]
fn the_beat_runs_the_layout_to_rest_and_stops(cx: &mut TestAppContext) {
    // The beat's timer is on the app's background executor, so the test drives the
    // clock rather than waiting on it — the same door the autosave tests use.
    let clock = Clock(cx.executor());
    let (_dir, window, mut cx) = linked_vault(cx);
    cx.simulate_keystrokes("space g");
    assert!(
        window
            .update(&mut cx, |ws, _window, _cx| ws.graph_beat_running())
            .unwrap(),
        "opening the graph starts the beat"
    );

    clock.pause(&mut cx, std::time::Duration::from_secs(10));
    assert!(
        window
            .update(&mut cx, |ws, _window, _cx| ws.graph_settled())
            .unwrap(),
        "the layout came to rest on its own"
    );
    assert!(
        !window
            .update(&mut cx, |ws, _window, _cx| ws.graph_beat_running())
            .unwrap(),
        "and the beat stopped rather than ticking a still graph"
    );
}

/// A press that barely moves is a click, not a grab. Until the pointer has travelled
/// past the slop the node is **not pinned and not moved at all** — which matters most in
/// the projected view, where the world point under the cursor at the node's depth can sit
/// a long way from the node itself, so a press that grabbed on the first pixel of jitter
/// threw the layout across the screen.
#[gpui::test]
fn a_press_that_barely_moves_never_grabs_the_node(cx: &mut TestAppContext) {
    let (_dir, window, mut cx) = linked_vault(cx);
    cx.simulate_keystrokes("space g");
    paint(&mut cx, &window);

    let (slot, at) = node(&mut cx, &window, "b.md");
    let before = sim_positions(&mut cx, &window)[slot];

    press(&mut cx, at);
    pointer(
        &mut cx,
        gpui::point(at.x + gpui::px(3.0), at.y + gpui::px(2.0)),
        true,
    );
    assert!(
        !window
            .update(&mut cx, |ws, _window, _cx| ws.graph_pinned())
            .unwrap()[slot],
        "5 px of jitter is not a drag"
    );
    assert_eq!(
        sim_positions(&mut cx, &window)[slot],
        before,
        "and the node did not move at all"
    );

    // Past the line, the very same press is a drag.
    let far = gpui::point(at.x + gpui::px(30.0), at.y - gpui::px(20.0));
    pointer(&mut cx, far, true);
    assert!(
        window
            .update(&mut cx, |ws, _window, _cx| ws.graph_pinned())
            .unwrap()[slot],
        "past the slop, the press grabs the node"
    );
    release(&mut cx, far, gpui::Modifiers::default());
}

/// A projection is a snapshot: it holds the nodes of the graph as it was when it was
/// built, and its slots are that graph's slots. The frame the view is holding can be
/// bigger, smaller, or a different neighbourhood — which is what a pointer event meets
/// when it lands between a widened frame arriving and that frame being painted. Reaching
/// past the picture's own end was the crash: "index out of bounds: the len is 12 but the
/// index is 12", from pressing `]` in the projected view and moving the mouse.
#[gpui::test]
fn a_projection_only_ever_answers_about_the_picture_it_made(cx: &mut TestAppContext) {
    let (_dir, window, mut cx) = hub_vault(cx);
    cx.simulate_keystrokes("space g");
    paint(&mut cx, &window);
    command_line("graph-local 1", &mut cx);
    cx.simulate_keystrokes("space g");
    paint(&mut cx, &window);
    cx.simulate_keystrokes("3");
    paint(&mut cx, &window);
    // The picture on the shelf is the two-node one. Widen a hop and hold the frame that
    // comes back WITHOUT shipping it: the view still paints two nodes.
    let (_summary, wide) = window
        .update(&mut cx, |ws, _window, cx| ws.graph_local_step(1, cx))
        .unwrap()
        .expect("a hop out is a step");
    assert!(
        wide.nodes.len() > 2,
        "the frame must outgrow the picture for this to test anything: {}",
        wide.nodes.len()
    );
    let box_px = window
        .update(&mut cx, |ws, _window, cx| ws.graph_canvas(cx))
        .unwrap()
        .expect("the canvas has been measured by now");
    let at = [box_px[0] + box_px[2] / 2.0, box_px[1] + box_px[3] / 2.0];
    // Before the fix this panicked inside the projection: it walked the frame's nodes and
    // indexed its own.
    let hit = window
        .update(&mut cx, |ws, _window, cx| {
            ws.graph_projection_hit(&wide, at, cx)
        })
        .unwrap();
    // Whatever it answers, it can only answer about nodes it actually projected.
    if let Some(slot) = hit {
        assert!(
            window
                .update(&mut cx, |ws, _window, cx| ws.graph_node_screen(slot, cx))
                .unwrap()
                .is_some(),
            "it returned slot {slot}, which is not in the picture it made"
        );
    }
}

/// `escape` in the graph puts down the chosen node and stays in the graph. It used
/// to be bound to `note.focus-editor`, whose handler moved the pane back to the last
/// note tab — which is why it felt like escape closed the graph. Leaving the tab is tab
/// paging, as it is for every tab; the window's pane command is not a graph door.
#[gpui::test]
fn escape_puts_down_the_chosen_node_and_keeps_the_graph(cx: &mut TestAppContext) {
    let (_dir, window) = vault_with(cx, &[("a.md", "see [[b]]\n"), ("b.md", "back to [[a]]\n")]);
    let mut cx = VisualTestContext::from_window(window.into(), cx);
    let selected = |cx: &mut VisualTestContext| {
        window
            .update(cx, |ws, _window, cx| ws.graph_selected(cx))
            .unwrap()
    };
    show(&mut cx, &window, "a.md");
    cx.simulate_keystrokes("space g");
    paint(&mut cx, &window);

    cx.simulate_keystrokes("l");
    assert!(
        selected(&mut cx).is_some(),
        "`l` chose the node nearest the middle"
    );
    cx.simulate_keystrokes("escape");
    assert_eq!(selected(&mut cx), None, "`escape` put the node down");
    assert!(
        graph(&window, &mut cx),
        "and the graph is still what is on screen"
    );

    // Choosing again works, so the key cleared a decision rather than breaking the
    // keyboard: the next `l` starts from the middle, as it does on a fresh graph.
    cx.simulate_keystrokes("l");
    assert!(selected(&mut cx).is_some(), "a node can be chosen again");

    // The pane command is not a way out: the graph is a tab like any other, and in a
    // one-pane window `ctrl-w l` has no pane on the right to hand the keyboard to.
    cx.simulate_keystrokes("ctrl-w l");
    assert!(
        graph(&window, &mut cx),
        "`ctrl-w l` is the pane on the right, not a graph door"
    );

    // Leaving is tab paging.
    cx.simulate_keystrokes("g T");
    assert!(!graph(&window, &mut cx), "`g T` pages to the note tab");
}

/// `ctrl`+`shift`+arrow is the node's arrow form: the bare arrows are the camera, the
/// shift forms move the camera further, and the `ctrl` forms move what `enter` opens.
/// Pinned against `hjkl` rather than against a node count, because which node is nearest
/// is the layout's business — which verb a key reaches is not.
#[gpui::test]
fn ctrl_shift_arrows_choose_the_node_as_hjkl_does(cx: &mut TestAppContext) {
    let (_dir, window) = vault_with(cx, &[("a.md", "see [[b]]\n"), ("b.md", "back to [[a]]\n")]);
    let mut cx = VisualTestContext::from_window(window.into(), cx);
    let selected = |cx: &mut VisualTestContext| {
        window
            .update(cx, |ws, _window, cx| ws.graph_selected(cx))
            .unwrap()
    };
    show(&mut cx, &window, "a.md");
    cx.simulate_keystrokes("space g");
    paint(&mut cx, &window);

    cx.simulate_keystrokes("l");
    let by_letter = selected(&mut cx);
    assert!(by_letter.is_some(), "`l` chose the node nearest the middle");

    cx.simulate_keystrokes("escape");
    assert_eq!(selected(&mut cx), None, "put the node down first");
    cx.simulate_keystrokes("ctrl-shift-right");
    assert_eq!(
        selected(&mut cx),
        by_letter,
        "the same choice, from the arrow form"
    );

    // The camera keys stayed the camera: a bare arrow moves the view and leaves the
    // chosen node where it was.
    cx.simulate_keystrokes("escape");
    cx.simulate_keystrokes("right");
    assert_eq!(selected(&mut cx), None, "a bare arrow chose nothing");
}
