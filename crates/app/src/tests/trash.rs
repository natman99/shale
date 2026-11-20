//! The trash, driven the way the app drives it: the tree's `shift-d`, the `yes`
//! the prompt asks for, and the status line that has to say where the note went.
//!
//! The core half (`shale_core::trash`'s own tests) pins the move, the stamp
//! directory and the refusal to restore over a taken path. What is pinned here
//! is the part only the app can see: that a delete in the tree goes through the
//! trash rather than around it, and that the reader is told the way back.

use shale_core::vault::rel_text;

use std::path::PathBuf;

use super::*;

/// The status line, where a delete reports where it actually put the note.
fn status(window: &WindowHandle<Workspace>, cx: &mut VisualTestContext) -> String {
    window.update(cx, |ws, _window, _cx| ws.status()).unwrap()
}

/// What the vault's trash is holding, as the paths the notes came from. Read off
/// the disk rather than through the workspace, so a test cannot pass by asking
/// the same object that made the claim.
fn trashed_origins(dir: &std::path::Path) -> Vec<String> {
    let root = dir.join(".shale/trash");
    let mut found = Vec::new();
    let mut stack = vec![root.clone()];
    while let Some(dir) = stack.pop() {
        for entry in std::fs::read_dir(&dir)
            .ok()
            .into_iter()
            .flatten()
            .filter_map(|entry| entry.ok())
        {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
                continue;
            }
            if let Ok(rel) = path.strip_prefix(&root) {
                let origin = rel.components().skip(1).collect::<PathBuf>();
                found.push(rel_text(&origin));
            }
        }
    }
    found.sort();
    found
}

/// A deleted note is not gone: it is under `.shale/trash/`, holding the path it
/// had, and the status line says both where it went and how to get it back.
#[gpui::test]
fn a_deleted_note_goes_to_the_trash_and_says_so(cx: &mut TestAppContext) {
    let (dir, window) = workspace(cx, &["Note.md"]);
    let cx = &mut VisualTestContext::from_window(window.into(), cx);

    cx.simulate_keystrokes("ctrl-w h shift-d");
    cx.simulate_input("yes");
    cx.simulate_keystrokes("enter");

    assert!(
        !dir.path().join("Note.md").exists(),
        "the vault no longer holds it"
    );
    assert_eq!(
        trashed_origins(dir.path()),
        vec!["Note.md".to_string()],
        "the trash holds it under the path it came from"
    );
    let said = status(&window, cx);
    assert!(
        said.contains("to the trash"),
        "the status says where: {said}"
    );
    assert!(
        said.contains(":trash restore"),
        "and names the way back: {said}"
    );
}

/// The strip's rows, as the last frame drew them: key, depth, text.
fn strip_rows(
    window: &WindowHandle<Workspace>,
    cx: &mut VisualTestContext,
) -> Vec<(usize, u8, String)> {
    window
        .update(cx, |ws, _window, _cx| ws.sidebar_rows())
        .unwrap()
}

/// What the open picker would choose, rendered the way a test reads a row.
fn choice(window: &WindowHandle<Workspace>, cx: &mut VisualTestContext) -> Option<String> {
    window
        .update(cx, |ws, _window, cx| ws.picker_choice(cx))
        .unwrap()
}

/// How many rows the picker is offering, or `None` while none is open.
fn matches(window: &WindowHandle<Workspace>, cx: &mut VisualTestContext) -> Option<usize> {
    window
        .update(cx, |ws, _window, cx| ws.picker_matches(cx))
        .unwrap()
}

/// Delete the note the tree is on, through the prompt's `yes`. The `k k` clamps the
/// selection to the tree's first row, so "the note the tree is on" is the same note
/// in every test that calls this.
fn delete_from_tree(cx: &mut VisualTestContext) {
    cx.simulate_keystrokes("ctrl-w h k k shift-d");
    cx.simulate_input("yes");
    cx.simulate_keystrokes("enter");
}

/// The trash view, with the keyboard in it and its first row selected.
fn open_trash_view(window: &WindowHandle<Workspace>, cx: &mut VisualTestContext) {
    type_command("sidebar trash", cx);
    cx.simulate_keystrokes("ctrl-w l j");
    window
        .update(cx, |ws, _window, _cx| {
            assert!(ws.sidebar_selection().is_some())
        })
        .unwrap();
}

/// The strip's trash view lists what a delete put there, and `enter` puts it back:
/// the file, the tree's row, and the status line that says which happened.
#[gpui::test]
fn the_trash_view_lists_a_deleted_note_and_enter_brings_it_back(cx: &mut TestAppContext) {
    let (dir, window) = workspace(cx, &["Note.md"]);
    let cx = &mut VisualTestContext::from_window(window.into(), cx);

    delete_from_tree(cx);
    open_trash_view(&window, cx);

    let listed = strip_rows(&window, cx);
    assert_eq!(listed.len(), 1, "one row for one trashed note");
    assert!(
        listed[0].2.starts_with("Note.md · "),
        "the row says the path it came from and when it went in: {}",
        listed[0].2
    );

    cx.simulate_keystrokes("enter");
    assert!(dir.path().join("Note.md").is_file(), "the note is back");
    assert!(
        trashed_origins(dir.path()).is_empty(),
        "and the trash is empty"
    );
    let said = status(&window, cx);
    assert_eq!(said, "restored Note.md", "the status says which: {said}");
    let (rows, _) = state(&window, cx);
    assert_eq!(
        rows,
        vec![PathBuf::from("Note.md")],
        "and the tree has its row back"
    );
}

/// A restore that would land on a note written since is refused, named, and
/// changes nothing — the one thing a trash can be blamed for.
#[gpui::test]
fn a_restore_over_a_note_written_since_is_refused(cx: &mut TestAppContext) {
    let (dir, window) = workspace(cx, &["Note.md"]);
    let cx = &mut VisualTestContext::from_window(window.into(), cx);

    delete_from_tree(cx);
    std::fs::write(dir.path().join("Note.md"), "# Written since\n").unwrap();

    open_trash_view(&window, cx);
    cx.simulate_keystrokes("enter");

    let said = status(&window, cx);
    assert!(
        said.contains("already exists"),
        "the refusal names the clash: {said}"
    );
    assert_eq!(
        std::fs::read_to_string(dir.path().join("Note.md")).unwrap(),
        "# Written since\n",
        "the note written since is untouched"
    );
    assert_eq!(
        trashed_origins(dir.path()),
        vec!["Note.md".to_string()],
        "and the trashed copy is still there to be dealt with"
    );
}

/// `:trash restore` names the note through the picker, and what was typed seeds it
/// rather than having to match it exactly.
#[gpui::test]
fn trash_restore_names_the_note_through_the_picker(cx: &mut TestAppContext) {
    let (dir, window) = workspace(cx, &["Note.md", "Other.md"]);
    let cx = &mut VisualTestContext::from_window(window.into(), cx);

    delete_from_tree(cx);
    type_command("trash restore No", cx);

    assert_eq!(
        matches(&window, cx),
        Some(1),
        "the seed narrowed to one row"
    );
    let chosen = choice(&window, cx).unwrap_or_default();
    assert!(
        chosen.starts_with("restore ") && chosen.ends_with("/Note.md"),
        "the row carries the note's place in the trash: {chosen}"
    );

    cx.simulate_keystrokes("enter");
    assert!(dir.path().join("Note.md").is_file(), "and it came back");
    assert!(
        dir.path().join("Other.md").is_file(),
        "and the note that was never deleted is where it was"
    );
}

/// An empty trash has nothing to name: the command says so instead of opening a
/// field with no rows in it.
#[gpui::test]
fn an_empty_trash_says_so_instead_of_opening_a_picker(cx: &mut TestAppContext) {
    let (_dir, window) = workspace(cx, &["Note.md"]);
    let cx = &mut VisualTestContext::from_window(window.into(), cx);

    type_command("trash restore", cx);
    let said = status(&window, cx);
    assert_eq!(
        said, "nothing is in the trash",
        "no picker, one sentence: {said}"
    );
    assert_eq!(matches(&window, cx), None, "and no picker is open");
}

/// Emptying the trash is the unlink, so it asks for the word `yes` — and `no` is
/// an answer that changes nothing.
#[gpui::test]
fn emptying_the_trash_asks_for_the_word_yes(cx: &mut TestAppContext) {
    let (dir, window) = workspace(cx, &["Note.md"]);
    let cx = &mut VisualTestContext::from_window(window.into(), cx);

    delete_from_tree(cx);
    assert_eq!(trashed_origins(dir.path()).len(), 1);

    type_command("trash empty", cx);
    cx.simulate_input("no");
    cx.simulate_keystrokes("enter");
    assert_eq!(
        trashed_origins(dir.path()).len(),
        1,
        "`no` means the trash keeps the note"
    );
    assert_eq!(status(&window, cx), "nothing purged");

    type_command("trash empty", cx);
    cx.simulate_input("yes");
    cx.simulate_keystrokes("enter");
    assert!(
        trashed_origins(dir.path()).is_empty(),
        "and `yes` empties it"
    );
    let said = status(&window, cx);
    assert_eq!(
        said, "emptied the trash: 1 note gone",
        "and says how many: {said}"
    );
}

/// `shift-d` in the trash view is the tree's key for the same job, and here it can
/// only mean one thing: the note is already out of the vault, so this is the unlink.
#[gpui::test]
fn shift_d_in_the_trash_view_purges_after_the_word_yes(cx: &mut TestAppContext) {
    let (dir, window) = workspace(cx, &["Note.md"]);
    let cx = &mut VisualTestContext::from_window(window.into(), cx);

    delete_from_tree(cx);
    open_trash_view(&window, cx);

    cx.simulate_keystrokes("shift-d");
    let asked = window
        .update(cx, |ws, _window, cx| ws.prompt_text(cx))
        .unwrap_or_default();
    assert!(asked.is_some(), "the purge asks before it unlinks");
    assert_eq!(
        trashed_origins(dir.path()).len(),
        1,
        "and nothing is gone until the word arrives"
    );

    cx.simulate_input("yes");
    cx.simulate_keystrokes("enter");

    assert!(
        trashed_origins(dir.path()).is_empty(),
        "the note is gone for good"
    );
    assert!(
        !dir.path().join("Note.md").exists(),
        "and it did not come back on the way out"
    );
    let said = status(&window, cx);
    assert_eq!(
        said, "purged Note.md for good",
        "named by where it came from: {said}"
    );
}

/// A deleted note's links are not rewritten, so a restore does not have to undo
/// anything: the note that links it never stopped pointing, and the restored note
/// is a note again to the index as well as to the disk.
#[gpui::test]
fn a_restored_note_is_a_note_again_to_the_index(cx: &mut TestAppContext) {
    let (dir, window) = vault_with(
        cx,
        &[
            ("Holder.md", "Links [[Gone]] and stays.\n"),
            ("Gone.md", "# Gone\n\nWas here.\n"),
        ],
    );
    let cx = &mut VisualTestContext::from_window(window.into(), cx);

    // Delete `Gone.md` through the tree: it is the first row (G comes before H), so
    // clamping to the top lands on it. Then the prompt's `yes`.
    cx.simulate_keystrokes("ctrl-w h k k shift-d");
    cx.simulate_input("yes");
    cx.simulate_keystrokes("enter");
    assert!(!dir.path().join("Gone.md").exists());
    // The hook asks the resolver's name table, which is keyed lowercase — the same
    // spelling a typed link is matched on.
    let gone = window
        .update(cx, |ws, _window, _cx| ws.knows_link("gone"))
        .unwrap();
    assert!(
        !gone,
        "with the note in the trash, the name resolves to nothing"
    );

    open_trash_view(&window, cx);
    cx.simulate_keystrokes("enter");
    assert!(dir.path().join("Gone.md").is_file(), "the file is back");

    // The holder's link was never rewritten, so there is nothing to un-do: the name
    // it points at is a note again, and the window knows it without the holder being
    // re-indexed.
    let known = window
        .update(cx, |ws, _window, _cx| ws.knows_link("gone"))
        .unwrap();
    assert!(known, "the holder's link points at a note again");
}

/// A folder is not a note: it has nothing to protect, so it still unlinks, and
/// the status line does not send the reader looking for a folder in the trash.
#[gpui::test]
fn a_deleted_folder_still_gone_straight(cx: &mut TestAppContext) {
    let (dir, window) = workspace(cx, &["Note.md"]);
    let cx = &mut VisualTestContext::from_window(window.into(), cx);

    cx.simulate_keystrokes("ctrl-shift-n");
    cx.simulate_input("inbox");
    cx.simulate_keystrokes("enter");
    assert!(dir.path().join("inbox").is_dir());

    // The tree lists folders before notes, so walking up from wherever the
    // selection landed reaches the folder row.
    cx.simulate_keystrokes("ctrl-w h k k k");
    window
        .update(cx, |ws, _window, _cx| {
            assert_eq!(ws.tree_selection(), Some(PathBuf::from("inbox")));
        })
        .unwrap();

    cx.simulate_keystrokes("shift-d");
    cx.simulate_input("yes");
    cx.simulate_keystrokes("enter");

    assert!(
        !dir.path().join("inbox").exists(),
        "an empty folder is gone, not parked"
    );
    assert!(
        trashed_origins(dir.path()).is_empty(),
        "and nothing went into the trash to be looked for later"
    );
    let said = status(&window, cx);
    assert_eq!(
        said, "deleted inbox",
        "the wording matches what happened: {said}"
    );
}
