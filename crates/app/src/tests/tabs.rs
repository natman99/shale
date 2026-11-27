//! Tabs (roadmap P3.1): what a tab is, what the keys and the command line do to the
//! bar, and what an exit owes a note that is not on screen.
//!
//! The behaviour these pin is the behaviour the design chose over the cheaper one:
//! **the editor belongs to the tab**, so a tab keeps its cursor, its scroll, its
//! folds, its view and its undo history, and a quit owes every note on the bar rather
//! than the one under the cursor.

use super::*;
use shale_core::session::{Jump, Session, Tab};

/// The note in tab `index`, and whether it is ahead of its file.
fn tabs(window: &WindowHandle<Workspace>, cx: &mut VisualTestContext) -> Vec<(String, bool)> {
    window
        .update(cx, |ws, _window, cx| {
            ws.tab_paths(cx)
                .into_iter()
                .map(|(path, dirty)| {
                    (
                        path.map(|path| path.display().to_string())
                            .unwrap_or_else(|| "—".to_string()),
                        dirty,
                    )
                })
                .collect()
        })
        .unwrap()
}

/// Which tab is on screen.
fn marker(window: &WindowHandle<Workspace>, cx: &mut VisualTestContext) -> usize {
    window
        .update(cx, |ws, _window, _cx| ws.tab_index())
        .unwrap()
}

/// The buffer of the tab on screen.
fn buffer(window: &WindowHandle<Workspace>, cx: &mut VisualTestContext) -> String {
    window
        .update(cx, |ws, _window, cx| ws.buffer_text(cx))
        .unwrap()
}

/// The status line.
fn say(window: &WindowHandle<Workspace>, cx: &mut VisualTestContext) -> String {
    window.update(cx, |ws, _window, _cx| ws.status()).unwrap()
}

/// Open a note through the same door the tree and the picker use. Generic over the
/// test context because the helpers that build a window have a `TestAppContext` and
/// the ones that drive keys have a `VisualTestContext`.
fn show<C: gpui::AppContext>(cx: &mut C, window: &WindowHandle<Workspace>, note: &str) {
    window
        .update(cx, |ws, _window, cx| ws.open_note(&PathBuf::from(note), cx))
        .unwrap();
}

/// Type a command line and press enter.
fn command_line(line: &str, cx: &mut VisualTestContext) {
    cx.simulate_keystrokes("escape :");
    cx.simulate_input(line);
    cx.simulate_keystrokes("enter");
}

/// A vault with two notes, `a.md` open in the window's first tab.
fn two_notes(
    cx: &mut TestAppContext,
) -> (
    tempfile::TempDir,
    WindowHandle<Workspace>,
    VisualTestContext,
) {
    let (dir, window) = vault_with(cx, &[("a.md", "first\n"), ("b.md", "second\n")]);
    let mut cx = VisualTestContext::from_window(window.into(), cx);
    show(&mut cx, &window, "a.md");
    (dir, window, cx)
}

/// One note, one buffer per window (roadmap P4.17). A second tab of a note is a
/// second *view* of it, not a second copy: an edit made in one is in the other,
/// the file gets both, and saving clears the dot everywhere the note is shown.
/// Two copies of one file saving over each other is the bug this rules out — and
/// it is the same fact P4.0b needs when a note is open in a tab *and* embedded in
/// the note beside it.
#[gpui::test]
fn two_tabs_of_one_note_are_one_buffer(cx: &mut TestAppContext) {
    let (dir, window, mut cx) = two_notes(cx);
    window
        .update(&mut cx, |ws, _window, _cx| ws.set_autosave(false))
        .unwrap();
    cx.simulate_keystrokes("A");
    cx.simulate_input(" first");
    command_line("tabnew", &mut cx);
    // The tab that did not exist when the first edit was made already has it, and
    // adds its own on the end of the same text.
    cx.simulate_keystrokes("A");
    cx.simulate_input(" second");
    assert_eq!(
        tabs(&window, &mut cx),
        vec![("a.md".into(), true), ("a.md".into(), true)],
        "both views of the note are dirty, because it is the note that is dirty"
    );
    command_line("w", &mut cx);
    assert_eq!(
        std::fs::read_to_string(dir.path().join("a.md")).unwrap(),
        "first first second\n",
        "one file, both edits, in the order they were made"
    );
    assert_eq!(
        tabs(&window, &mut cx),
        vec![("a.md".into(), false), ("a.md".into(), false)],
        "and saving the note puts both dots out"
    );
}

/// Preview protects its own view and not the note (roadmap P4.17). Two tabs of one
/// note share one buffer, so a flag on the text would let the reading view lock the
/// editing view out — which is what a user reading the top of a note in preview
/// while holding the bottom in another tab would hit.
#[gpui::test]
fn preview_one_tab_does_not_lock_the_other_tab_of_the_same_note(cx: &mut TestAppContext) {
    let (dir, window, mut cx) = two_notes(cx);
    window
        .update(&mut cx, |ws, _window, _cx| ws.set_autosave(false))
        .unwrap();
    command_line("tabnew", &mut cx);
    command_line("preview", &mut cx);
    // The reading view refuses the edit...
    cx.simulate_keystrokes("x");
    assert_eq!(
        std::fs::read_to_string(dir.path().join("a.md")).unwrap(),
        "first\n",
        "the file is untouched, as it was"
    );
    // ...and the live view of the same note takes the very same keystroke.
    cx.simulate_keystrokes("g t");
    cx.simulate_keystrokes("x");
    command_line("w", &mut cx);
    assert_eq!(
        std::fs::read_to_string(dir.path().join("a.md")).unwrap(),
        "irst\n",
        "the other tab edited the shared note"
    );
    assert_eq!(
        tabs(&window, &mut cx),
        vec![("a.md".into(), false), ("a.md".into(), false)],
        "and both views agree the note is saved"
    );
}

/// `:tabnew` puts the note in hand in a second tab, and the new tab is the one on
/// screen: two tabs on one note is the "read the top of this while I edit the bottom
/// of it" case, and it is why a tab's identity is an id rather than its path.
#[gpui::test]
fn tabnew_opens_the_note_in_hand_again(cx: &mut TestAppContext) {
    let (_dir, window, mut cx) = two_notes(cx);
    assert_eq!(tabs(&window, &mut cx), vec![("a.md".into(), false)]);
    command_line("tabnew", &mut cx);
    assert_eq!(
        tabs(&window, &mut cx),
        vec![("a.md".into(), false), ("a.md".into(), false)],
        "the bar has the note twice"
    );
    assert_eq!(marker(&window, &mut cx), 1, "and the new one is on screen");
    assert_eq!(buffer(&window, &mut cx), "first\n", "loaded from disk");
}

/// `ctrl-t` makes a **blank** tab (ruled 2026-11-27): no path, no text, and the start
/// block on screen — the tab a window on an empty vault starts with. The key used to
/// duplicate the note in hand; `:tabnew` kept that, and the key moved to what readers
/// of other apps already reach for.
#[gpui::test]
fn ctrl_t_makes_a_blank_tab(cx: &mut TestAppContext) {
    let (_dir, window, mut cx) = two_notes(cx);
    cx.simulate_keystrokes("ctrl-t");
    assert_eq!(
        tabs(&window, &mut cx),
        vec![("a.md".into(), false), ("—".into(), false)],
        "the new tab holds no note"
    );
    assert_eq!(marker(&window, &mut cx), 1, "and it is the one on screen");
    assert_eq!(buffer(&window, &mut cx), "", "an empty buffer");
    assert_eq!(
        say(&window, &mut cx),
        "2 tabs",
        "and the bar said how many it has"
    );

    // Typing in it is the blank tab's own story: the first line names it on `:w`.
    cx.simulate_keystrokes("i");
    cx.simulate_input("A note named by its first line");
    command_line("w", &mut cx);
    assert_eq!(
        tabs(&window, &mut cx),
        vec![
            ("a.md".into(), false),
            ("A note named by its first line.md".into(), false)
        ],
        "and the blank tab became a note the way it always did"
    );
}

/// `g t` and `g T` walk the tabs, wrapping, and the buffer that comes with them is the
/// tab's own.
#[gpui::test]
fn g_t_and_g_capital_walk_the_tabs(cx: &mut TestAppContext) {
    let (_dir, window, mut cx) = two_notes(cx);
    command_line("tabnew", &mut cx);
    show(&mut cx, &window, "b.md");
    assert_eq!(
        tabs(&window, &mut cx),
        vec![("a.md".into(), false), ("b.md".into(), false)],
        "opening a note fills the tab in hand rather than adding another"
    );

    cx.simulate_keystrokes("g T");
    assert_eq!(marker(&window, &mut cx), 0);
    assert_eq!(buffer(&window, &mut cx), "first\n");
    // Wrapping, because a tab bar is a handful of rows and counting them is worse.
    cx.simulate_keystrokes("g T");
    assert_eq!(marker(&window, &mut cx), 1);
    cx.simulate_keystrokes("g t");
    assert_eq!(marker(&window, &mut cx), 0);
}

/// The reason the editor belongs to the tab rather than to the window: the cursor and
/// the undo history are the tab's, so switching tabs cannot undo another note's work
/// and cannot move a cursor the user left somewhere else.
#[gpui::test]
fn a_tab_keeps_its_own_cursor_and_undo(cx: &mut TestAppContext) {
    let (_dir, window, mut cx) = two_notes(cx);
    // Type in the first tab.
    cx.simulate_keystrokes("A");
    cx.simulate_input(" typed");
    assert_eq!(buffer(&window, &mut cx), "first typed\n");

    command_line("tabnew", &mut cx);
    show(&mut cx, &window, "b.md");
    // The new tab is a different note with its own buffer, and its own undo stack:
    // `u` here has nothing to undo.
    cx.simulate_keystrokes("escape u");
    assert_eq!(
        buffer(&window, &mut cx),
        "second\n",
        "undo in the other tab did not touch this one"
    );

    // And the first tab still holds what was typed in it, unsaved.
    cx.simulate_keystrokes("g T");
    assert_eq!(buffer(&window, &mut cx), "first typed\n");
    assert!(
        tabs(&window, &mut cx)[0].1,
        "and the bar says it is ahead of its file"
    );
}

/// Opening a note the bar already holds goes to that tab instead of putting the note
/// on the bar twice — Obsidian's rule, and the one that stops following three links
/// from making three tabs.
#[gpui::test]
fn opening_an_open_note_finds_its_tab(cx: &mut TestAppContext) {
    let (_dir, window, mut cx) = two_notes(cx);
    command_line("tabnew", &mut cx);
    show(&mut cx, &window, "b.md");
    show(&mut cx, &window, "a.md");
    assert_eq!(
        tabs(&window, &mut cx),
        vec![("a.md".into(), false), ("b.md".into(), false)],
        "no third tab, and the second still holds b.md"
    );
    assert_eq!(marker(&window, &mut cx), 0, "and the frame moved");
}

/// A jump out of a note nobody has written yet does not read the arriving note over
/// that note's tab. The tab is unsaved work's only home: the note registry holds a
/// `Weak` per path, so the moment a tab stops holding a note its buffer is gone and the
/// next open re-reads the file. The report was a block jump doing exactly that — the bar
/// lost the note, no dot lit for it, and `ctrl-o` served the version on disk.
#[gpui::test]
fn a_jump_out_of_an_unsaved_note_opens_a_new_tab(cx: &mut TestAppContext) {
    let (_dir, window, mut cx) = two_notes(cx);
    cx.simulate_keystrokes("A");
    cx.simulate_input(" typed");
    show(&mut cx, &window, "b.md");

    assert_eq!(
        tabs(&window, &mut cx),
        vec![("a.md".into(), true), ("b.md".into(), false)],
        "the unsaved note keeps its tab and its dot"
    );
    assert_eq!(
        marker(&window, &mut cx),
        1,
        "and the jump went where it was asked"
    );

    // The keyboard follows a tab change one frame later, so the keystroke has to
    // arrive after that frame or it lands in the tab that already left.
    repaint(&mut cx);
    cx.simulate_keystrokes("ctrl-o");
    assert_eq!(
        buffer(&window, &mut cx),
        "first typed\n",
        "and coming back finds the edits, not the copy on disk"
    );
    assert_eq!(
        tabs(&window, &mut cx),
        vec![("a.md".into(), true), ("b.md".into(), false)],
        "and the way back goes to the tab that was there, rather than adding a third"
    );
}

/// The same rule for a tab whose text has **no file**. A thought typed into a blank tab
/// is held nowhere else — no path, so no registry entry, no dot anyone can act on — so a
/// jump that lands on that tab opens a tab of its own instead of reading the arriving
/// note over the thought. The probe that found this typed a line into a blank tab,
/// followed a link, and got an empty buffer back.
#[gpui::test]
fn a_jump_does_not_read_over_a_tab_whose_text_has_no_file(cx: &mut TestAppContext) {
    let (_dir, window) = vault_with(cx, &[("b.md", "second\n")]);
    let mut cx = VisualTestContext::from_window(window.into(), cx);
    cx.simulate_keystrokes("i");
    cx.simulate_input("a thought worth keeping");
    show(&mut cx, &window, "b.md");

    assert_eq!(
        tabs(&window, &mut cx),
        vec![("—".into(), true), ("b.md".into(), false)],
        "the blank tab keeps its tab and its dot"
    );
    assert_eq!(
        marker(&window, &mut cx),
        1,
        "and the jump went where it was asked"
    );

    repaint(&mut cx);
    cx.simulate_keystrokes("g T");
    assert_eq!(
        buffer(&window, &mut cx),
        "a thought worth keeping",
        "and walking back finds the thought, not an empty tab"
    );
}

/// Asking for the note that is already on screen is a reload, not a jump: it stays in
/// its own tab even with edits in it, because the tab and the buffer are the same pair
/// and there is nothing to move. Without this the rule would answer `:e` on a dirty
/// note by putting a second copy of it on the bar.
#[gpui::test]
fn reloading_a_dirty_note_keeps_its_tab(cx: &mut TestAppContext) {
    let (_dir, window, mut cx) = two_notes(cx);
    cx.simulate_keystrokes("A");
    cx.simulate_input(" typed");
    show(&mut cx, &window, "a.md");
    assert_eq!(
        tabs(&window, &mut cx),
        vec![("a.md".into(), true)],
        "one tab, not two"
    );
    assert_eq!(
        buffer(&window, &mut cx),
        "first typed\n",
        "and the edits are intact"
    );
}

/// The rule is about unsaved work, not about jumps. A jump out of a note that is
/// written to disk still reads the arriving note into the tab on screen, so following
/// links does not pile tabs up — the invariant `opening_an_open_note_finds_its_tab`
/// pins, which this would break if the new tab were unconditional.
#[gpui::test]
fn a_jump_out_of_a_saved_note_still_reads_over_the_tab(cx: &mut TestAppContext) {
    let (_dir, window, mut cx) = two_notes(cx);
    show(&mut cx, &window, "b.md");
    assert_eq!(tabs(&window, &mut cx), vec![("b.md".into(), false)]);
    assert_eq!(marker(&window, &mut cx), 0, "one tab, not two");
}

/// `:tabclose` writes the note before the tab goes. A tab the user closed is not a
/// wish to lose the note, and a write that fails keeps the tab open.
#[gpui::test]
fn closing_a_tab_writes_its_note(cx: &mut TestAppContext) {
    let (dir, window, mut cx) = two_notes(cx);
    cx.simulate_keystrokes("A");
    cx.simulate_input(" saved");
    command_line("tabclose", &mut cx);
    assert_eq!(
        std::fs::read_to_string(dir.path().join("a.md")).unwrap(),
        "first saved\n",
        "the note reached the disk"
    );
    assert_eq!(
        tabs(&window, &mut cx),
        vec![("—".into(), false)],
        "and the tab went"
    );
}

/// Closing the only tab leaves an empty tab rather than an empty window: the window
/// keeps its at-least-one-tab invariant, which is what lets every part of it ask for
/// "the note" and get an answer, and the user keeps a place to type.
#[gpui::test]
fn closing_the_last_tab_leaves_an_empty_one(cx: &mut TestAppContext) {
    let (_dir, window, mut cx) = two_notes(cx);
    command_line("tabclose", &mut cx);
    assert_eq!(tabs(&window, &mut cx), vec![("—".into(), false)]);
    assert_eq!(buffer(&window, &mut cx), "");
    assert!(say(&window, &mut cx).contains("no note open"));
    // And the note is still the window's to open again.
    cx.simulate_keystrokes("i typed");
    assert_eq!(buffer(&window, &mut cx), "typed");
}

/// `:tabonly` closes the rest, and each of *their* notes is written on the way out by
/// the same rule `:tabclose` follows. The tab that stays is the one the user is looking
/// at: `:tabonly` is not a save, so its dot stays lit.
#[gpui::test]
fn tab_only_closes_the_rest(cx: &mut TestAppContext) {
    let (dir, window, mut cx) = two_notes(cx);
    command_line("tabnew", &mut cx);
    show(&mut cx, &window, "b.md");
    cx.simulate_keystrokes("A");
    cx.simulate_input(" saved");
    // A second note made dirty in the tab that is about to be closed away.
    cx.simulate_keystrokes("escape g T");
    cx.simulate_keystrokes("A");
    cx.simulate_input(" x");
    cx.simulate_keystrokes("escape g t");
    command_line("tabonly", &mut cx);
    assert_eq!(
        tabs(&window, &mut cx),
        vec![("b.md".into(), true)],
        "one tab, still ahead of its file"
    );
    assert_eq!(
        std::fs::read_to_string(dir.path().join("a.md")).unwrap(),
        "first x\n",
        "the tab that went was written on the way out"
    );
    assert_eq!(
        std::fs::read_to_string(dir.path().join("b.md")).unwrap(),
        "second\n",
        "the tab that stayed was not"
    );
}

/// A quit owes every tab, not the one under the cursor: with autosave off, a note
/// dirty in the background is enough to refuse `:q`, because the user chose to save by
/// hand and the choice belongs to that note too.
#[gpui::test]
fn quit_refuses_a_dirty_background_tab(cx: &mut TestAppContext) {
    let (_dir, window, mut cx) = two_notes(cx);
    // The choice the test is about: the user saves by hand, so a quit may not do it
    // for them.
    window
        .update(&mut cx, |ws, _window, _cx| ws.set_autosave(false))
        .unwrap();
    cx.simulate_keystrokes("A");
    cx.simulate_input(" unsaved");
    command_line("tabnew", &mut cx);
    command_line("q", &mut cx);
    assert_eq!(
        tabs(&window, &mut cx),
        // Both views of the note light. `dirty` is a fact about the note's text
        // compared to its file, not about which view happened to hold the
        // keyboard when the edit was made (roadmap P4.17).
        vec![("a.md".into(), true), ("a.md".into(), true)],
        "the window is still up, with every view of the dirty note lit"
    );
    assert!(
        window
            .update(&mut cx, |ws, _window, cx| ws.any_tab_is_dirty(cx))
            .unwrap(),
        "and the note is still unsaved, not written on the way out"
    );
    assert!(
        say(&window, &mut cx).contains(":q!"),
        "and the bar names the way out: {}",
        say(&window, &mut cx)
    );
}

/// The other half of that promise, now `:wq`'s rather than `:q`'s: a quit that was
/// asked to write writes every tab, so a note edited in the background is not lost
/// to the exit. `:q` on its own refuses the same situation instead.
#[gpui::test]
fn wq_writes_every_tab_when_autosave_is_on(cx: &mut TestAppContext) {
    let (dir, window) = vault_with(cx, &[("a.md", "first\n"), ("b.md", "second\n")]);
    window
        .update(cx, |ws, _window, _cx| ws.set_autosave(true))
        .unwrap();
    let mut cx = VisualTestContext::from_window(window.into(), cx);
    show(&mut cx, &window, "a.md");
    cx.simulate_keystrokes("A");
    cx.simulate_input(" saved");
    command_line("tabnew", &mut cx);
    command_line("wq", &mut cx);
    assert_eq!(
        std::fs::read_to_string(dir.path().join("a.md")).unwrap(),
        "first saved\n",
        "the background tab was written on the way out"
    );
}

/// The autosave debounce belongs to the tab: typing in one tab must not cancel another
/// tab's pending write, or the note the user left would sit unwritten until something
/// else happened to touch it.
#[gpui::test]
fn a_tab_switch_does_not_cancel_another_tabs_write(cx: &mut TestAppContext) {
    let (dir, window) = vault_with(cx, &[("a.md", "first\n"), ("b.md", "second\n")]);
    window
        .update(cx, |ws, _window, _cx| ws.set_autosave(true))
        .unwrap();
    let mut cx = VisualTestContext::from_window(window.into(), cx);
    show(&mut cx, &window, "a.md");
    let clock = Clock(cx.executor());
    cx.simulate_keystrokes("A");
    cx.simulate_input(" saved");
    // Switch away before the countdown fires, then let it fire.
    command_line("tabnew", &mut cx);
    clock.pause(&mut cx, Duration::from_millis(2100));
    assert_eq!(
        std::fs::read_to_string(dir.path().join("a.md")).unwrap(),
        "first saved\n",
        "the tab that was left behind still wrote itself"
    );
    assert!(
        !tabs(&window, &mut cx)[0].1,
        "and its dot went out on the bar"
    );
}

/// Losing the window is the other half of "the user stopped typing", and it owes every
/// tab: the note the user left behind on the bar is not a note they stopped caring
/// about. `autosave_every_tab` is what the blur hook calls.
#[gpui::test]
fn a_blur_owes_every_tab(cx: &mut TestAppContext) {
    let (dir, window) = vault_with(cx, &[("a.md", "first\n"), ("b.md", "second\n")]);
    window
        .update(cx, |ws, _window, _cx| ws.set_autosave(true))
        .unwrap();
    let mut cx = VisualTestContext::from_window(window.into(), cx);
    show(&mut cx, &window, "a.md");
    cx.simulate_keystrokes("A");
    cx.simulate_input(" one");
    command_line("tabnew", &mut cx);
    show(&mut cx, &window, "b.md");
    cx.simulate_keystrokes("A");
    cx.simulate_input(" two");
    window
        .update(&mut cx, |ws, _window, cx| ws.autosave_every_tab(cx))
        .unwrap();
    assert_eq!(
        std::fs::read_to_string(dir.path().join("a.md")).unwrap(),
        "first one\n",
        "the tab that was left behind"
    );
    assert_eq!(
        std::fs::read_to_string(dir.path().join("b.md")).unwrap(),
        "second two\n",
        "and the one that had the keyboard"
    );
}

/// The session remembers the tabs, in order, with the view each was in — a tab keeps
/// its own view, which is what the per-tab editor makes free.
#[gpui::test]
fn a_session_reopens_every_tab(cx: &mut TestAppContext) {
    let session = Session {
        window: None,
        open_note: Some(PathBuf::from("b.md")),
        cursor: None,
        scroll_y: None,
        expanded: vec![],
        view: Some("raw".into()),
        focus: None,
        focus_scope: None,
        typewriter: None,
        tree_visible: None,
        sidebar_visible: None,
        sidebar_view: None,
        sidebar_pinned: None,
        jumps_back: vec![],
        jumps_forward: vec![],
        tabs: vec![
            Tab {
                path: Some(PathBuf::from("a.md")),
                view: "live".into(),
                pinned: false,
                graph: false,
                camera: None,
                mode: None,
                orientation: None,
            },
            Tab {
                path: Some(PathBuf::from("b.md")),
                view: "preview".into(),
                pinned: false,
                graph: false,
                camera: None,
                mode: None,
                orientation: None,
            },
        ],
        active_tab: Some(1),
        // No `panes`/`layout`: one pane, the shape from before windows could split.
        panes: vec![],
        layout: None,
        active_pane: None,
        graph_filter: None,
    };
    let (_dir, window) =
        session::vault_with_session(cx, &[("a.md", "first\n"), ("b.md", "second\n")], &session);
    let mut cx = VisualTestContext::from_window(window.into(), cx);
    assert_eq!(
        tabs(&window, &mut cx),
        vec![("a.md".into(), false), ("b.md".into(), false)],
        "both tabs came back, in order"
    );
    assert_eq!(marker(&window, &mut cx), 1, "and the one with the keyboard");
    assert_eq!(buffer(&window, &mut cx), "second\n");
    // Preview takes edits, which is how the view is checked without a test hook.
    cx.simulate_keystrokes("i typed");
    assert_eq!(
        buffer(&window, &mut cx),
        "second\n",
        "the restored tab came back in preview"
    );
    cx.simulate_keystrokes("g T");
    cx.simulate_keystrokes("i typed");
    assert_eq!(
        buffer(&window, &mut cx),
        "typedfirst\n",
        "and the other one did not"
    );
}

/// A tab whose note was deleted while Shale was closed is not a tab any more: it is
/// dropped, and the window still has the one it started with.
#[gpui::test]
fn a_session_tab_whose_note_is_gone_is_dropped(cx: &mut TestAppContext) {
    let session = Session {
        window: None,
        open_note: Some(PathBuf::from("gone.md")),
        cursor: None,
        scroll_y: None,
        expanded: vec![],
        view: Some("live".into()),
        focus: None,
        focus_scope: None,
        typewriter: None,
        tree_visible: None,
        sidebar_visible: None,
        sidebar_view: None,
        sidebar_pinned: None,
        jumps_back: vec![Jump {
            path: Some(PathBuf::from("a.md")),
            cursor: 0,
        }],
        jumps_forward: vec![],
        tabs: vec![
            Tab {
                path: Some(PathBuf::from("gone.md")),
                view: "live".into(),
                pinned: false,
                graph: false,
                camera: None,
                mode: None,
                orientation: None,
            },
            Tab {
                path: Some(PathBuf::from("a.md")),
                view: "live".into(),
                pinned: false,
                graph: false,
                camera: None,
                mode: None,
                orientation: None,
            },
        ],
        active_tab: Some(0),
        panes: vec![],
        layout: None,
        active_pane: None,
        graph_filter: None,
    };
    let (_dir, window) = session::vault_with_session(cx, &[("a.md", "first\n")], &session);
    let mut cx = VisualTestContext::from_window(window.into(), cx);
    assert_eq!(tabs(&window, &mut cx), vec![("a.md".into(), false)]);
    assert_eq!(marker(&window, &mut cx), 0);
}

/// `:tabmove` is the one tab command with a number, and the number is where the tab
/// goes: the tab bar gets ordered without dragging anything.
#[gpui::test]
fn tab_move_reorders_the_bar(cx: &mut TestAppContext) {
    let (_dir, window, mut cx) = two_notes(cx);
    command_line("tabnew", &mut cx);
    show(&mut cx, &window, "b.md");
    command_line("tabmove 1", &mut cx);
    assert_eq!(
        tabs(&window, &mut cx),
        vec![("b.md".into(), false), ("a.md".into(), false)],
        "the tab in hand moved to the front"
    );
    assert_eq!(
        marker(&window, &mut cx),
        0,
        "and it is still the one on screen"
    );
}

/// One tab is not a thing to walk, and saying so is better than a key that appears to
/// do nothing.
#[gpui::test]
fn walking_one_tab_says_so(cx: &mut TestAppContext) {
    let (_dir, window, mut cx) = two_notes(cx);
    cx.simulate_keystrokes("g t");
    assert!(say(&window, &mut cx).contains("only one tab"));
    assert_eq!(marker(&window, &mut cx), 0);
}

/// The title the window manager was given. It is written while the frame is drawn,
/// so asking for it means drawing a frame first. Unlike the other helpers here it
/// needs no window handle: the title lives on the test window, not on the workspace.
fn title(cx: &mut VisualTestContext) -> Option<String> {
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.window_title()
}

/// The window is titled for its vault and the note on screen, and follows the tab
/// that is on screen. This is what `alt-tab` and a window list have to say about the
/// window, so two vaults open at once have to be tellible apart without one.
#[gpui::test]
fn the_window_is_titled_for_its_vault_and_note(cx: &mut TestAppContext) {
    let (dir, window) = vault_with(cx, &[("a.md", "first\n"), ("notes/Deep Note.md", "deep\n")]);
    let mut cx = VisualTestContext::from_window(window.into(), cx);
    let vault = dir
        .path()
        .file_name()
        .unwrap()
        .to_string_lossy()
        .into_owned();
    show(&mut cx, &window, "a.md");
    assert_eq!(
        title(&mut cx).as_deref(),
        Some(format!("{vault} — a").as_str()),
        "the vault, then the note"
    );

    // The note's own name: not its folder, not its extension, because the title is
    // not a path and the tab bar names the same note the same way.
    show(&mut cx, &window, "notes/Deep Note.md");
    assert_eq!(
        title(&mut cx).as_deref(),
        Some(format!("{vault} — Deep Note").as_str())
    );

    // The graph tab has no note, and the title says *which window this is* rather
    // than which view of it happens to be up, so it goes back to the vault alone.
    cx.simulate_keystrokes("space g");
    assert_eq!(title(&mut cx).as_deref(), Some(vault.as_str()));

    // Paging back to the note brings its name back: the title tracks the tab on screen,
    // not the last note that was opened. The graph leaves by tab paging like every other
    // tab — the window's pane command is not a graph door.
    cx.simulate_keystrokes("g T");
    assert_eq!(
        title(&mut cx).as_deref(),
        Some(format!("{vault} — Deep Note").as_str())
    );
}

/// A window with nothing to name is named for its vault alone: no "no note", and no
/// program name, which tells anyone with two vaults open nothing.
#[gpui::test]
fn an_empty_window_is_titled_for_its_vault(cx: &mut TestAppContext) {
    let (dir, window) = workspace(cx, &[]);
    let mut cx = VisualTestContext::from_window(window.into(), cx);
    let vault = dir
        .path()
        .file_name()
        .unwrap()
        .to_string_lossy()
        .into_owned();
    assert_eq!(title(&mut cx).as_deref(), Some(vault.as_str()));
}

// ---------------------------------------------------------------------------
// The tab's pin (roadmap P4.13a): "do not replace me"
// ---------------------------------------------------------------------------

/// Which tabs carry the pin mark.
fn pins(window: &WindowHandle<Workspace>, cx: &mut VisualTestContext) -> Vec<bool> {
    window
        .update(cx, |ws, _window, cx| {
            ws.tab_state(cx).iter().map(|tab| tab.pinned).collect()
        })
        .unwrap()
}

/// The rule the dirty-tab rule could not state: a clean tab is normally safe to read a
/// jump into, and a **pinned** one never is. The ask outlives the moment — that is the
/// whole point of asking.
#[gpui::test]
fn a_pinned_tab_is_not_the_tab_a_jump_reads_over(cx: &mut TestAppContext) {
    let (_dir, window, mut cx) = two_notes(cx);
    command_line("pin", &mut cx);
    assert_eq!(
        say(&window, &mut cx),
        "this tab is pinned — a jump opens a new tab"
    );
    assert_eq!(pins(&window, &mut cx), vec![true], "the mark is on the tab");

    show(&mut cx, &window, "b.md");
    assert_eq!(
        tabs(&window, &mut cx),
        vec![("a.md".into(), false), ("b.md".into(), false)],
        "the note that was here keeps its tab; the arriving one took a new one"
    );
    assert_eq!(
        marker(&window, &mut cx),
        1,
        "and the jump went where it was asked"
    );
    assert_eq!(
        pins(&window, &mut cx),
        vec![true, false],
        "the pin stayed on the tab it was set on, not on whichever tab is on screen"
    );
}

/// A pinned tab that is *also* unsaved opens exactly one new tab. The two reasons not
/// to reuse a tab are one decision, not a stack.
#[gpui::test]
fn a_pinned_tab_that_is_dirty_opens_one_new_tab(cx: &mut TestAppContext) {
    let (_dir, window, mut cx) = two_notes(cx);
    cx.simulate_keystrokes("A");
    cx.simulate_input(" typed");
    command_line("pin", &mut cx);
    show(&mut cx, &window, "b.md");
    assert_eq!(
        tabs(&window, &mut cx),
        vec![("a.md".into(), true), ("b.md".into(), false)],
        "two tabs, not three"
    );
}

/// The pin is not a lock on the note. A door that asks for the note this tab already
/// holds still comes to this tab — otherwise a pinned tab would answer `:e` on its own
/// note by putting a second copy of it on the bar.
#[gpui::test]
fn a_pinned_tab_still_answers_a_door_that_asks_for_its_note(cx: &mut TestAppContext) {
    let (_dir, window, mut cx) = two_notes(cx);
    command_line("pin", &mut cx);
    show(&mut cx, &window, "a.md");
    assert_eq!(
        tabs(&window, &mut cx),
        vec![("a.md".into(), false)],
        "one tab"
    );
    assert_eq!(pins(&window, &mut cx), vec![true], "still pinned");
}

/// `:pin` is a toggle, and each way says what it did — the mark is small, and the line
/// is where a user learns what the mark means.
#[gpui::test]
fn pinning_is_a_toggle_and_says_which_way_it_went(cx: &mut TestAppContext) {
    let (_dir, window, mut cx) = two_notes(cx);
    command_line("pin", &mut cx);
    command_line("pin", &mut cx);
    assert_eq!(
        say(&window, &mut cx),
        "this tab is not pinned — a jump may read over it"
    );
    assert_eq!(pins(&window, &mut cx), vec![false]);
    show(&mut cx, &window, "b.md");
    assert_eq!(
        tabs(&window, &mut cx),
        vec![("b.md".into(), false)],
        "and with the pin off, the jump read over the tab as it always did"
    );
}

/// The graph tab is never the tab a jump reads over — `note_tab` moves the frame off it
/// first — so a pin there would be a mark promising nothing. It says so, and the note
/// tab that stayed behind is not pinned either.
#[gpui::test]
fn the_graph_tab_refuses_a_pin(cx: &mut TestAppContext) {
    let (_dir, window, mut cx) = two_notes(cx);
    cx.simulate_keystrokes("space g");
    cx.run_until_parked();
    command_line("pin", &mut cx);
    assert_eq!(
        say(&window, &mut cx),
        "the graph tab is never replaced by a jump"
    );
    assert_eq!(pins(&window, &mut cx), vec![false, false]);
}

/// A pin is a decision the user made about a tab, so it rides the session file — and it
/// comes back on the tab it was set on, not on whichever tab ends up on screen.
#[gpui::test]
fn a_pinned_tab_comes_back_pinned(cx: &mut TestAppContext) {
    let (_dir, window) = vault_with(cx, &[("a.md", "first\n"), ("b.md", "second\n")]);
    let snapshot = {
        let cx = &mut VisualTestContext::from_window(window.into(), cx);
        show(cx, &window, "a.md");
        cx.run_until_parked();
        command_line("pin", cx);
        show(cx, &window, "b.md");
        cx.run_until_parked();
        window
            .update(cx, |ws, _window, cx| ws.session_snapshot(cx))
            .unwrap()
    };
    assert_eq!(
        snapshot
            .tabs
            .iter()
            .map(|tab| tab.pinned)
            .collect::<Vec<_>>(),
        vec![true, false],
        "the pin was written on the tab that held it"
    );

    let (_dir2, restored) =
        session::vault_with_session(cx, &[("a.md", "first\n"), ("b.md", "second\n")], &snapshot);
    let mut cx = VisualTestContext::from_window(restored.into(), cx);
    assert_eq!(
        tabs(&restored, &mut cx),
        vec![("a.md".into(), false), ("b.md".into(), false)],
        "both tabs came back"
    );
    assert_eq!(
        pins(&restored, &mut cx),
        vec![true, false],
        "and the first is still pinned: a jump out of it opens a new tab"
    );
}

/// `:q` on a tab whose note is ahead of its file refuses, and names the note. The
/// word promises neither a save nor a discard, so the tab stays where it was and the
/// status bar says which of the two words the user meant.
#[gpui::test]
fn q_refuses_a_dirty_tab_and_names_it(cx: &mut TestAppContext) {
    let (dir, window, mut cx) = two_notes(cx);
    cx.simulate_keystrokes("A");
    cx.simulate_input(" unsaved");
    command_line("q", &mut cx);
    assert_eq!(
        std::fs::read_to_string(dir.path().join("a.md")).unwrap(),
        "first\n",
        "nothing was written"
    );
    assert_eq!(
        tabs(&window, &mut cx),
        vec![("a.md".into(), true)],
        "and the tab is where it was"
    );
    let said = say(&window, &mut cx);
    assert!(said.contains("a.md"), "the refusal names the note: {said}");
    assert!(said.contains(":q!"), "and the way through: {said}");
}

/// `:q!` is the bang that says they know: the tab goes, and the file stays exactly as
/// it was. The note on disk is not the user's to rewrite on someone else's word.
#[gpui::test]
fn q_force_closes_the_tab_and_leaves_the_file(cx: &mut TestAppContext) {
    let (dir, window, mut cx) = two_notes(cx);
    cx.simulate_keystrokes("A");
    cx.simulate_input(" unsaved");
    // A second tab of the same note, so closing one leaves the pane standing.
    command_line("tabnew", &mut cx);
    command_line("q!", &mut cx);
    assert_eq!(
        tabs(&window, &mut cx),
        vec![("a.md".into(), true)],
        "one tab went and the other is still ahead of the disk"
    );
    assert_eq!(
        std::fs::read_to_string(dir.path().join("a.md")).unwrap(),
        "first\n",
        "the bang writes nothing"
    );
}

/// A clean tab has nothing to argue about: `:q` closes it and the keyboard lands on
/// the tab beside it.
#[gpui::test]
fn q_closes_a_clean_tab(cx: &mut TestAppContext) {
    let (_dir, window, mut cx) = two_notes(cx);
    command_line("tabnew", &mut cx);
    command_line("q", &mut cx);
    assert_eq!(tabs(&window, &mut cx), vec![("a.md".into(), false)]);
}

/// `:qall` is the whole run, and the whole run takes the same argument as `:q`: a
/// note ahead of its file stops it and names itself.
#[gpui::test]
fn qall_refuses_while_a_note_is_ahead_of_its_file(cx: &mut TestAppContext) {
    let (dir, window, mut cx) = two_notes(cx);
    cx.simulate_keystrokes("A");
    cx.simulate_input(" unsaved");
    command_line("qall", &mut cx);
    assert_eq!(
        std::fs::read_to_string(dir.path().join("a.md")).unwrap(),
        "first\n",
        "nothing was written"
    );
    let said = say(&window, &mut cx);
    assert!(said.contains("a.md"), "the refusal names the note: {said}");
    assert!(said.contains(":qall!"), "and the way through: {said}");
}

/// `:wall` is the write half of that word: every dirty note in every window goes to
/// the disk, and the window stays exactly where it was.
#[gpui::test]
fn wall_writes_every_tab_and_stays(cx: &mut TestAppContext) {
    let (dir, window, mut cx) = two_notes(cx);
    cx.simulate_keystrokes("A");
    cx.simulate_input(" unsaved");
    command_line("wall", &mut cx);
    assert_eq!(
        std::fs::read_to_string(dir.path().join("a.md")).unwrap(),
        "first unsaved\n",
        "the note is on disk"
    );
    assert_eq!(
        tabs(&window, &mut cx),
        vec![("a.md".into(), false)],
        "and the window is still here, with nothing ahead of its file"
    );
}

/// `:wqall` is the word that means the whole run: every window, and the dirty notes
/// with them. Plain `:q` refused this situation; this one writes and leaves.
#[gpui::test]
fn wqall_writes_and_leaves(cx: &mut TestAppContext) {
    let (dir, _window, mut cx) = two_notes(cx);
    cx.simulate_keystrokes("A");
    cx.simulate_input(" unsaved");
    command_line("wqall", &mut cx);
    assert_eq!(
        std::fs::read_to_string(dir.path().join("a.md")).unwrap(),
        "first unsaved\n",
        "the write happened"
    );
}

// The panel marks and where they live. A mark is in its panel's card while the panel is
// on screen, and joins the tab bar only when the panel is away — so a mark has two
// homes per panel, and which one is on screen changes with the layout and with how many
// panes the window holds. The tests therefore name the mark rather than measure it:
// `panel-chevron <panel> <home>`, the debug selector `panel_chevron` sets on itself.
const TREE_IN_CARD: &str = "panel-chevron tree card";
const TREE_IN_BAR: &str = "panel-chevron tree bar-0";
const STRIP_IN_BAR: &str = "panel-chevron strip bar-0";
const STRIP_IN_CARD: &str = "panel-chevron strip card";

fn draw(cx: &mut VisualTestContext) {
    for _ in 0..2 {
        cx.update(|window, cx| window.draw(cx).clear(cx));
    }
}

fn click(cx: &mut VisualTestContext, selector: &'static str) {
    let bounds = cx
        .debug_bounds(selector)
        .unwrap_or_else(|| panic!("no mark named `{selector}` on screen"));
    let at = gpui::point(
        bounds.origin.x + bounds.size.width / 2.,
        bounds.origin.y + bounds.size.height / 2.,
    );
    cx.simulate_mouse_down(at, gpui::MouseButton::Left, gpui::Modifiers::default());
    cx.simulate_mouse_up(at, gpui::MouseButton::Left, gpui::Modifiers::default());
    cx.run_until_parked();
    draw(cx);
}

fn marks(
    window: &WindowHandle<Workspace>,
    cx: &mut VisualTestContext,
) -> (&'static str, &'static str) {
    window.update(cx, |ws, _w, _cx| ws.chrome_marks()).unwrap()
}

fn panels(window: &WindowHandle<Workspace>, cx: &mut VisualTestContext) -> (bool, bool) {
    window
        .update(cx, |ws, _w, _cx| (ws.tree_visible(), ws.sidebar_visible()))
        .unwrap()
}

/// The marks are the mouse's answer to `space e` and `space b`, and they go through the
/// same door: the tree hides, and the status line says so in the same words. Each mark
/// toggles from wherever it lives — its panel's card while the panel is open, the end of
/// the tab bar once it is not — and the mark in the bar is what opens it again.
#[gpui::test]
fn the_panel_marks_toggle_the_panels_and_move_to_where_the_panel_is(cx: &mut TestAppContext) {
    let (_dir, window, mut cx) = two_notes(cx);
    draw(&mut cx);
    assert_eq!(panels(&window, &mut cx), (true, false), "the default state");
    assert_eq!(
        marks(&window, &mut cx),
        (
            crate::style::GLYPH_TREE_OPEN,
            crate::style::GLYPH_STRIP_CLOSED
        ),
        "the mark's weight is its panel's state: filled open, hollow closed"
    );

    // The tree is open, so its mark is in the card's corner, not in the bar.
    click(&mut cx, TREE_IN_CARD);
    assert_eq!(
        panels(&window, &mut cx),
        (false, false),
        "the mark closed the tree"
    );
    assert_eq!(
        window.read_with(&cx, |ws, _| ws.status()).unwrap(),
        "tree hidden"
    );

    // Now the bar has it, at its left end, and that is what opens the tree again.
    click(&mut cx, TREE_IN_BAR);
    assert_eq!(
        panels(&window, &mut cx),
        (true, false),
        "the bar's mark opened it"
    );

    // The strip was closed, so its mark was at the bar's right end...
    click(&mut cx, STRIP_IN_BAR);
    assert_eq!(
        panels(&window, &mut cx),
        (true, true),
        "...and that mark opened the strip"
    );
    assert_eq!(
        window.read_with(&cx, |ws, _| ws.status()).unwrap(),
        "sidebar shown"
    );
    assert_eq!(
        marks(&window, &mut cx),
        (
            crate::style::GLYPH_TREE_OPEN,
            crate::style::GLYPH_STRIP_OPEN
        ),
        "both marks filled"
    );

    // ...and now it is in the strip's own corner, where it closes it again.
    click(&mut cx, STRIP_IN_CARD);
    assert_eq!(panels(&window, &mut cx), (true, false));
}

/// Nothing answers at the other home: with the tree open there is no mark at the bar's
/// left end, and with it closed there is none in the card's corner. The mark is one
/// control that moves, not two that overlap.
#[gpui::test]
fn a_panel_has_exactly_one_mark_at_a_time(cx: &mut TestAppContext) {
    let (_dir, window, mut cx) = two_notes(cx);
    draw(&mut cx);
    assert!(
        cx.debug_bounds(TREE_IN_BAR).is_none(),
        "the tree was already open, and the bar's left end holds no mark to close it"
    );
    assert_eq!(
        panels(&window, &mut cx),
        (true, false),
        "and it stayed open"
    );
    click(&mut cx, TREE_IN_CARD);
    assert_eq!(
        panels(&window, &mut cx),
        (false, false),
        "the card's corner did"
    );
    assert!(
        cx.debug_bounds(TREE_IN_CARD).is_none(),
        "with the tree gone the card is not drawn, so nothing answers there"
    );
    assert_eq!(
        panels(&window, &mut cx),
        (false, false),
        "and it stayed closed"
    );

    // Counted, not just clicked: a panel answers at exactly one place per frame, so a
    // bar copy left behind when the card grows its own would be caught here even if no
    // click happened to land on it.
    macro_rules! drawn {
        () => {{
            let d = window
                .update(&mut cx, |ws, _w, _cx| ws.chrome_drawn())
                .unwrap();
            let names: Vec<String> = d.iter().map(|s| s.to_string()).collect();
            (
                names.iter().filter(|s| s.as_str() == "tree").count(),
                names.iter().filter(|s| s.as_str() == "strip").count(),
            )
        }};
    }
    // Both away: the bar carries each one.
    assert_eq!(drawn!(), (1, 1), "one mark per panel, both away");
    // The tree open: its card carries it, and the bar's copy is gone. A bar copy left
    // behind here would count two, even though no test click lands on it.
    click(&mut cx, TREE_IN_BAR);
    draw(&mut cx);
    assert_eq!(drawn!(), (1, 1), "still one, with the tree in its card");
    // The strip open too: same story on the other side.
    click(&mut cx, STRIP_IN_BAR);
    draw(&mut cx);
    assert_eq!(drawn!(), (1, 1), "still one, with the strip in its card");
}

/// Closing a panel that holds the keyboard hands the keys to the note — the mark is not
/// allowed to leave the keyboard sitting on a row that is no longer drawn, which is the
/// same rule `space e` already follows.
#[gpui::test]
fn closing_a_focused_panel_with_its_mark_hands_the_keys_to_the_note(cx: &mut TestAppContext) {
    let (_dir, window, mut cx) = two_notes(cx);
    draw(&mut cx);
    cx.simulate_keystrokes("ctrl-w h");
    let focused = window
        .update(&mut cx, |ws, window, _cx| {
            ws.tree_focus().is_focused(window)
        })
        .unwrap();
    assert!(focused, "the tree has the keyboard");

    click(&mut cx, TREE_IN_CARD);
    let (tree_open, note_focused) = window
        .update(&mut cx, |ws, window, cx| {
            (ws.tree_visible(), ws.editor_is_focused(window, cx))
        })
        .unwrap();
    assert!(!tree_open, "the tree is gone");
    assert!(note_focused, "and the note has the keyboard");
}

/// The marks belong to the window, not to a note tab: with the graph on screen the tree's
/// mark is still in its card's corner and still closes it.
#[gpui::test]
fn the_marks_are_there_with_the_graph_tab_on_screen(cx: &mut TestAppContext) {
    let (_dir, window, mut cx) = two_notes(cx);
    cx.simulate_keystrokes("space g");
    draw(&mut cx);
    assert!(window.read_with(&cx, |ws, _cx| ws.showing_graph()).unwrap());
    click(&mut cx, TREE_IN_CARD);
    assert!(!window.read_with(&cx, |ws, _cx| ws.tree_visible()).unwrap());
}

/// A split window draws a pair of marks per pane, and every one of them answers.
///
/// They used to share one element id: gpui keys a stateful element's click handler,
/// hover and tooltip by the chain of element ids above it, and no pane in the tree
/// carries an id, so two panes' marks landed on one shared state — and only one mark
/// per panel answered the mouse. The user's report: "the show sidebar buttons only work
/// on the leftmost (or original/primary) pane… the tooltips for the buttons work on the
/// first pane but not on the others."
#[gpui::test]
fn every_pane_s_marks_answer(cx: &mut TestAppContext) {
    let (_dir, window, mut cx) = two_notes(cx);
    cx.simulate_keystrokes("ctrl-w v");
    cx.run_until_parked();
    cx.simulate_keystrokes("space e");
    cx.run_until_parked();
    draw(&mut cx);
    assert_eq!(
        window.read_with(&cx, |ws, _| ws.pane_count()).unwrap(),
        2,
        "the window is split"
    );
    assert_eq!(panels(&window, &mut cx), (false, false), "both panels away");

    for (tree, strip) in [
        ("panel-chevron tree bar-0", "panel-chevron strip bar-0"),
        ("panel-chevron tree bar-1", "panel-chevron strip bar-1"),
    ] {
        click(&mut cx, tree);
        assert_eq!(
            panels(&window, &mut cx),
            (true, false),
            "{tree} opened the tree"
        );
        click(&mut cx, "panel-chevron tree card");
        assert_eq!(
            panels(&window, &mut cx),
            (false, false),
            "and the card's own mark closed it"
        );

        click(&mut cx, strip);
        assert_eq!(
            panels(&window, &mut cx),
            (false, true),
            "{strip} opened the sidebar"
        );
        click(&mut cx, "panel-chevron strip card");
        assert_eq!(
            panels(&window, &mut cx),
            (false, false),
            "and the card's own mark closed it"
        );
    }
}

/// The mark lives in its panel's card corner, and the card's header text used to start at
/// the card's own padding — so the sidebar's view name was drawn under the mark
/// (todo.md, 2026-11-17). The header now makes room. Measured rather than eyeballed: the
/// text box and the mark box must not overlap.
///
/// The tree card gets the same room on its other side (its mark is in the top-right
/// corner), unpinned: its header is the vault folder's name, and a fixture's temporary
/// folder is nowhere near long enough to reach the mark, so an assert there would stay
/// green with the padding removed.
#[gpui::test]
fn the_card_headers_start_clear_of_the_mark_in_their_corner(cx: &mut TestAppContext) {
    type PixelBox = gpui::Bounds<gpui::Pixels>;
    // `Pixels` has no `Add`; dividing by one pixel reads a coordinate as an `f32`.
    let left = |b: PixelBox| b.origin.x / gpui::px(1.);
    let right = |b: PixelBox| b.origin.x / gpui::px(1.) + b.size.width / gpui::px(1.);

    let (_dir, window, mut cx) = two_notes(cx);
    draw(&mut cx);
    click(&mut cx, STRIP_IN_BAR);
    assert_eq!(panels(&window, &mut cx), (true, true), "both panels open");
    draw(&mut cx);

    let strip_mark = cx
        .debug_bounds(STRIP_IN_CARD)
        .expect("the sidebar card's mark is on screen");
    let strip_header = cx
        .debug_bounds("sidebar-header")
        .expect("the sidebar card's header is on screen");
    assert!(
        left(strip_header) >= right(strip_mark),
        "the sidebar's name starts at x={}, inside its own mark which ends at x={}",
        left(strip_header),
        right(strip_mark)
    );
}
