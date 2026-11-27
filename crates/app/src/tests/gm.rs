//! The GM toolkit's doors (roadmap P7.4): `:gm-screen` and `:session [n]`.
//!
//! The rules these pin are the ones the shipped design chose over the cheaper
//! lookalikes: the screen is found by what it **declares**, not by a configured
//! name; the screen pane opens **without** taking the keyboard, because the screen
//! is read and the note in hand is written; the screen's tab is **pinned**, because
//! a reference pane a jump can read away is not a reference pane; and the session
//! spine is **props on a plain note**, so the door creates the convention rather
//! than a new kind of file.

use super::*;

/// Type a command line and press enter (the same helper `tests::panes` uses).
fn command_line(line: &str, cx: &mut VisualTestContext) {
    cx.simulate_keystrokes("escape :");
    cx.simulate_input(line);
    cx.simulate_keystrokes("enter");
}

fn panes(window: &WindowHandle<Workspace>, cx: &mut VisualTestContext) -> usize {
    window
        .update(cx, |ws, _window, _cx| ws.pane_count())
        .unwrap()
}

fn active(window: &WindowHandle<Workspace>, cx: &mut VisualTestContext) -> usize {
    window
        .update(cx, |ws, _window, _cx| ws.active_pane_ix())
        .unwrap()
}

fn pane_tabs(
    window: &WindowHandle<Workspace>,
    cx: &mut VisualTestContext,
    pix: usize,
) -> Vec<String> {
    window
        .update(cx, |ws, _window, cx| {
            ws.pane_tab_paths(pix, cx)
                .into_iter()
                .map(|p| {
                    // `rel_text`, not `display`: the assertions spell folder paths
                    // with `/`, and `display` gives `sessions\Session 12.md` on
                    // Windows.
                    p.map(|p| shale_core::vault::rel_text(&p))
                        .unwrap_or_else(|| "—".to_string())
                })
                .collect()
        })
        .unwrap()
}

fn pinned(window: &WindowHandle<Workspace>, cx: &mut VisualTestContext, pix: usize) -> Vec<bool> {
    window
        .update(cx, |ws, _window, _cx| ws.pane_tab_pinned(pix))
        .unwrap()
}

fn say(window: &WindowHandle<Workspace>, cx: &mut VisualTestContext) -> String {
    window.update(cx, |ws, _window, _cx| ws.status()).unwrap()
}

fn open_note(window: &WindowHandle<Workspace>, note: &str, cx: &mut VisualTestContext) {
    window
        .update(cx, |ws, _window, cx| ws.open_note(&PathBuf::from(note), cx))
        .unwrap();
}

/// `:gm-screen` in a vault with no screen: the note is **made** — declared, not
/// merely named — opened in a new pane to the right, pinned, and the keyboard
/// stays with the note the reader was in.
#[gpui::test]
fn gm_screen_starts_one_and_hands_it_a_pane_of_its_own(cx: &mut TestAppContext) {
    let (dir, window) = vault_with(cx, &[("session notes.md", "reading here\n")]);
    let mut cx = VisualTestContext::from_window(window.into(), cx);
    open_note(&window, "session notes.md", &mut cx);

    command_line("gm-screen", &mut cx);
    cx.simulate_keystrokes("escape");

    // The file exists and declares itself: the declaration is what the next
    // `:gm-screen` will find.
    let text = std::fs::read_to_string(dir.path().join("GM Screen.md")).unwrap();
    assert!(text.contains("type: gm-screen"), "{text}");

    // Two panes, the screen in the second, the keyboard still in the first.
    assert_eq!(panes(&window, &mut cx), 2);
    assert_eq!(pane_tabs(&window, &mut cx, 1), vec!["GM Screen.md"]);
    assert_eq!(active(&window, &mut cx), 0);
    // The screen's tab is pinned: a jump must not read the reference away.
    assert_eq!(pinned(&window, &mut cx, 1), vec![true]);
}

/// A second `:gm-screen` **finds** the screen — no second pane, no second file.
/// The find rule moves the tab into the pane with the keyboard, which is the
/// window's one rule for a note another pane already shows.
#[gpui::test]
fn gm_screen_twice_finds_the_screen_it_already_opened(cx: &mut TestAppContext) {
    let (dir, window) = vault_with(cx, &[]);
    let mut cx = VisualTestContext::from_window(window.into(), cx);

    command_line("gm-screen", &mut cx);
    cx.simulate_keystrokes("escape");
    assert_eq!(panes(&window, &mut cx), 2);

    command_line("gm-screen", &mut cx);
    cx.simulate_keystrokes("escape");

    assert_eq!(panes(&window, &mut cx), 2);
    let screens = std::fs::read_dir(dir.path())
        .unwrap()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_name().to_string_lossy().starts_with("GM Screen"))
        .count();
    assert_eq!(screens, 1, "the screen was made twice");
}

/// The screen is the note that **declares** `type: gm-screen`, wherever it lives
/// and whatever it is called: a hand-written screen is found, and no starter file
/// is minted beside it.
#[gpui::test]
fn a_declared_screen_is_found_not_replaced(cx: &mut TestAppContext) {
    let (dir, window) = vault_with(
        cx,
        &[(
            "campaign/watchboard.md",
            "---\ntype: gm-screen\n---\n# Watchboard\n",
        )],
    );
    let mut cx = VisualTestContext::from_window(window.into(), cx);

    command_line("gm-screen", &mut cx);
    cx.simulate_keystrokes("escape");

    assert_eq!(
        pane_tabs(&window, &mut cx, 1),
        vec!["campaign/watchboard.md"]
    );
    assert!(!dir.path().join("GM Screen.md").exists());
}

/// A session note born new carries the spine props: the campaign from config and
/// the number as a bare number (the timeline ruling), and it lands in the folder
/// config names.
#[gpui::test]
fn session_makes_the_note_with_its_spine_props(cx: &mut TestAppContext) {
    let mut config = test_config();
    config.index.enabled = false;
    config.gm.campaign = "Curse of Strahd".to_string();
    let (dir, window) = workspace_with(cx, &[], config);
    let mut cx = VisualTestContext::from_window(window.into(), cx);

    command_line("session 12", &mut cx);
    cx.simulate_keystrokes("escape");

    let text = std::fs::read_to_string(dir.path().join("sessions/Session 12.md")).unwrap();
    assert!(text.contains("campaign: Curse of Strahd"), "{text}");
    assert!(text.contains("session: 12"), "{text}");
    assert!(text.contains("# Session 12"), "{text}");
    // And it is on screen.
    assert_eq!(
        pane_tabs(&window, &mut cx, 0),
        vec!["sessions/Session 12.md"]
    );
}

/// `:session` on a note that exists opens it **without rewriting it**: the props
/// the author edited (or deliberately left out) are theirs, not the door's to
/// re-stamp.
#[gpui::test]
fn session_leaves_an_existing_note_alone(cx: &mut TestAppContext) {
    let (dir, window) = vault_with(
        cx,
        &[("sessions/Session 3.md", "# hand-written, no props\n")],
    );
    let mut cx = VisualTestContext::from_window(window.into(), cx);

    command_line("session 3", &mut cx);
    cx.simulate_keystrokes("escape");

    let text = std::fs::read_to_string(dir.path().join("sessions/Session 3.md")).unwrap();
    assert_eq!(text, "# hand-written, no props\n");
    assert_eq!(
        pane_tabs(&window, &mut cx, 0),
        vec!["sessions/Session 3.md"]
    );
}

/// Bare `:session` is tonight's: the **highest** number in the folder, not the
/// newest file — a backfilled `Session 3` must not become the latest when
/// `Session 12` exists.
#[gpui::test]
fn bare_session_opens_the_highest_number(cx: &mut TestAppContext) {
    let (dir, window) = vault_with(
        cx,
        &[
            ("sessions/Session 3.md", "---\nsession: 3\n---\n"),
            ("sessions/Session 12.md", "---\nsession: 12\n---\n"),
        ],
    );
    let mut cx = VisualTestContext::from_window(window.into(), cx);
    // Touch the 3 so "newest on disk" and "highest number" disagree.
    std::fs::File::open(dir.path().join("sessions/Session 3.md")).unwrap();

    command_line("session", &mut cx);
    cx.simulate_keystrokes("escape");

    assert_eq!(
        pane_tabs(&window, &mut cx, 0),
        vec!["sessions/Session 12.md"]
    );
}

/// Bare `:session` with nothing in the folder says so and points at the door that
/// starts one — a refusal is a sentence, not a silence.
#[gpui::test]
fn bare_session_with_no_notes_says_what_to_type(cx: &mut TestAppContext) {
    let (_dir, window) = vault_with(cx, &[]);
    let mut cx = VisualTestContext::from_window(window.into(), cx);

    command_line("session", &mut cx);

    assert!(say(&window, &mut cx).contains(":session 1"));
    assert_eq!(pane_tabs(&window, &mut cx, 0), vec!["—"]);
}
