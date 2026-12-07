//! The insert verbs (roadmap P7.3 M5, the 2026-11-13 ruling at `todo.md:15`):
//! `:callout [type]`, `:table [cols]`, and the frontmatter half of `:props`.
//!
//! These pin the Q7 shapes (2026-12-07): the callout caret lands on the title,
//! the table caret in the first cell, the table is header + separator + two
//! empty rows, and `:props` writes the empty frontmatter block exactly when the
//! note has none. All three are buffer work — the undo test is the proof.

use super::*;

/// Type a command line and press enter (no spin to pump: the insert verbs land
/// synchronously).
fn command_line(line: &str, cx: &mut VisualTestContext) {
    cx.simulate_keystrokes("escape :");
    cx.simulate_input(line);
    cx.simulate_keystrokes("enter");
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
}

fn open_note(window: &WindowHandle<Workspace>, note: &str, cx: &mut VisualTestContext) {
    window
        .update(cx, |ws, _window, cx| ws.open_note(&PathBuf::from(note), cx))
        .unwrap();
}

fn buffer(window: &WindowHandle<Workspace>, cx: &mut VisualTestContext) -> String {
    window
        .update(cx, |ws, _window, cx| ws.buffer_text(cx))
        .unwrap()
}

/// Where the caret sits, as a buffer byte offset.
fn caret(window: &WindowHandle<Workspace>, cx: &mut VisualTestContext) -> usize {
    window
        .update(cx, |ws, _window, cx| {
            ws.pane()
                .active_tab()
                .editor()
                .map(|editor| editor.read_with(cx, |editor, _cx| editor.cursor_offset()))
                .unwrap_or(usize::MAX)
        })
        .unwrap()
}

/// A note with room to stand the caret on its own line.
fn page_vault(cx: &mut TestAppContext, text: &str) -> (tempfile::TempDir, WindowHandle<Workspace>) {
    indexed_vault(cx, &[("page.md", text)])
}

#[gpui::test]
fn callout_inserts_a_box_with_the_caret_on_the_title(cx: &mut TestAppContext) {
    let (_dir, window) = page_vault(cx, "one\n\nthree\n");
    let cx = &mut VisualTestContext::from_window(window.into(), cx);
    open_note(&window, "page.md", cx);
    cx.simulate_keystrokes("escape j j"); // caret at the start of "three"
    let at = caret(&window, cx);
    assert_eq!(at, 5, "jj stands at the head of line three");

    command_line("callout", cx);

    let body = buffer(&window, cx);
    assert_eq!(
        body, "one\n\n> [!note] \n> \nthree\n",
        "the bare verb opens the default type, and the line that was there stays"
    );
    assert_eq!(
        caret(&window, cx),
        at + "> [!note] ".len(),
        "the caret sits on the title, ready to name it"
    );
}

#[gpui::test]
fn callout_takes_its_type_from_the_argument(cx: &mut TestAppContext) {
    let (_dir, window) = page_vault(cx, "one\n");
    let cx = &mut VisualTestContext::from_window(window.into(), cx);
    open_note(&window, "page.md", cx);
    cx.simulate_keystrokes("escape G");

    command_line("callout warning", cx);
    assert!(
        buffer(&window, cx).contains("> [!warning] "),
        "the type is the word after [!"
    );
}

#[gpui::test]
fn callout_refuses_a_type_that_could_break_the_header(cx: &mut TestAppContext) {
    let (_dir, window) = page_vault(cx, "one\n");
    let cx = &mut VisualTestContext::from_window(window.into(), cx);
    open_note(&window, "page.md", cx);
    cx.simulate_keystrokes("escape G");

    command_line("callout note]evil", cx);
    let body = buffer(&window, cx);
    assert_eq!(body, "one\n", "nothing was inserted");
    let status = window.update(cx, |ws, _w, _cx| ws.status()).unwrap();
    assert!(
        status.contains("one word"),
        "the refusal says what a type may be: {status}"
    );
}

#[gpui::test]
fn table_inserts_header_and_two_rows_with_the_caret_in_the_first_cell(cx: &mut TestAppContext) {
    let (_dir, window) = page_vault(cx, "one\n\nthree\n");
    let cx = &mut VisualTestContext::from_window(window.into(), cx);
    open_note(&window, "page.md", cx);
    cx.simulate_keystrokes("escape j j");
    let at = caret(&window, cx);

    command_line("table", cx);

    let body = buffer(&window, cx);
    assert_eq!(
        body, "one\n\n|  |  |  |\n| --- | --- | --- |\n|  |  |  |\n|  |  |  |\nthree\n",
        "header, separator, two empty rows — the Q7 skeleton"
    );
    assert_eq!(
        caret(&window, cx),
        at + "| ".len(),
        "the caret is in the first cell, ready to name it"
    );
}

#[gpui::test]
fn table_width_is_an_argument_and_a_refusal(cx: &mut TestAppContext) {
    let (_dir, window) = page_vault(cx, "one\n");
    let cx = &mut VisualTestContext::from_window(window.into(), cx);
    open_note(&window, "page.md", cx);
    cx.simulate_keystrokes("escape G");

    command_line("table 2", cx);
    let body = buffer(&window, cx);
    assert!(
        body.contains("|  |  |\n| --- | --- |"),
        "two columns: {body}"
    );
    let separators = body.matches("| --- ").count();

    command_line("table nine", cx);
    let status = window.update(cx, |ws, _w, _cx| ws.status()).unwrap();
    assert!(
        status.contains("a table width is a number"),
        "a word where a count belongs is refused: {status}"
    );
    assert_eq!(
        buffer(&window, cx).matches("| --- ").count(),
        separators,
        "the refusal inserted nothing"
    );
}

#[gpui::test]
fn props_writes_the_frontmatter_block_when_the_note_has_none(cx: &mut TestAppContext) {
    let (_dir, window) = page_vault(cx, "one\n\nthree\n");
    let cx = &mut VisualTestContext::from_window(window.into(), cx);
    open_note(&window, "page.md", cx);
    cx.simulate_keystrokes("escape j j");
    let at = caret(&window, cx);

    command_line("props", cx);

    let body = buffer(&window, cx);
    assert!(
        body.starts_with("---\n---\n"),
        "the empty block goes at the note head: {body}"
    );
    assert_eq!(
        caret(&window, cx),
        at + "---\n---\n".len(),
        "the caret moved with the text, not to the block"
    );
    let status = window.update(cx, |ws, _w, _cx| ws.status()).unwrap();
    assert!(
        status.contains("has no properties"),
        "and the usual read follows, honestly: {status}"
    );
}

#[gpui::test]
fn props_leaves_an_existing_block_alone(cx: &mut TestAppContext) {
    let (_dir, window) = page_vault(cx, "---\ntags: keep\n---\n# Page\n");
    let cx = &mut VisualTestContext::from_window(window.into(), cx);
    open_note(&window, "page.md", cx);
    cx.simulate_keystrokes("escape");

    command_line("props", cx);
    assert_eq!(
        buffer(&window, cx),
        "---\ntags: keep\n---\n# Page\n",
        "a note that has frontmatter is not touched"
    );
}

#[gpui::test]
fn one_undo_takes_an_inserted_block_back(cx: &mut TestAppContext) {
    let (_dir, window) = page_vault(cx, "one\n\nthree\n");
    let cx = &mut VisualTestContext::from_window(window.into(), cx);
    open_note(&window, "page.md", cx);
    cx.simulate_keystrokes("escape j j");

    command_line("table", cx);
    assert!(buffer(&window, cx).contains("| --- "));
    cx.simulate_keystrokes("escape u");
    assert_eq!(
        buffer(&window, cx),
        "one\n\nthree\n",
        "one undo step is one insertion"
    );
}
