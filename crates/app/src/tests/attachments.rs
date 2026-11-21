//! Pasting a picture into a note (roadmap P4.12): the file lands in the vault,
//! the embed lands at the caret, and the status line says which of those
//! happened — because from inside a note, "it worked" and "nothing happened"
//! look exactly the same.
//!
//! The core half (`shale_core::attachments`) pins the naming, the collision
//! suffix and the refusal to write over an attachment. What is pinned here is
//! the part only the app can see: that the paste key the reader already knows
//! is the one that does it, that a picture wins over the text a clipboard often
//! carries beside it, and that a refusal is said rather than swallowed.
//!
//! The test platform's clipboard holds a full `ClipboardItem`, so these tests
//! put a real picture on the clipboard and press the real key, rather than
//! reaching past the clipboard into the capture function.

use std::time::Duration;

use gpui::{ClipboardEntry, ClipboardItem, ClipboardString, Image, ImageFormat};

use super::*;

/// Bytes long enough to be a picture and short enough to read in a failure.
/// Nothing here decodes them: capture stores what it is handed, and the
/// renderer's problem with a fake picture is a separate promise.
const PNG: &[u8] = b"\x89PNG\r\n\x1a\n a picture as far as this test is concerned";

/// Put a picture on the clipboard the way another program would.
fn put_picture(cx: &mut VisualTestContext, format: ImageFormat, bytes: &[u8]) {
    cx.write_to_clipboard(ClipboardItem {
        entries: vec![ClipboardEntry::Image(Image {
            format,
            bytes: bytes.to_vec(),
            id: 7,
        })],
    });
}

/// What the vault's attachment folder holds, vault-relative. Read off the disk,
/// so the test cannot pass by asking the object that made the claim.
fn attached(dir: &std::path::Path) -> Vec<String> {
    let mut found: Vec<String> = std::fs::read_dir(dir.join("attachments"))
        .ok()
        .into_iter()
        .flatten()
        .filter_map(|entry| entry.ok())
        .filter(|entry| entry.path().is_file())
        .map(|entry| format!("attachments/{}", entry.file_name().to_string_lossy()))
        .collect();
    found.sort();
    found
}

/// Open the note in the window. `workspace` gives a window over a vault, not a
/// window with a note on screen — and a paste into whatever happens to be on
/// screen is not a paste into the note the test is about.
fn open_note(window: &WindowHandle<Workspace>, cx: &mut TestAppContext, name: &str) {
    window
        .update(cx, |ws, _window, cx| {
            ws.open_note(&std::path::PathBuf::from(name), cx)
        })
        .unwrap();
}

fn note_text(window: &WindowHandle<Workspace>, cx: &mut VisualTestContext) -> String {
    window
        .update(cx, |ws, _window, cx| {
            ws.editor()
                .unwrap()
                .read_with(cx, |editor, _cx| editor.text())
        })
        .unwrap()
}

fn status(window: &WindowHandle<Workspace>, cx: &mut VisualTestContext) -> String {
    window.update(cx, |ws, _window, _cx| ws.status()).unwrap()
}

/// The paste key a note already has, a picture on the clipboard: the file goes
/// under `attachments/`, the embed goes where the caret stands, and the bar says
/// what landed.
#[gpui::test]
fn a_pasted_picture_becomes_a_file_in_the_vault_and_an_embed(cx: &mut TestAppContext) {
    let (dir, window) = workspace(cx, &["Note.md"]);
    open_note(&window, cx, "Note.md");
    let cx = &mut VisualTestContext::from_window(window.into(), cx);

    put_picture(cx, ImageFormat::Png, PNG);
    cx.simulate_keystrokes("ctrl-shift-v");
    cx.run_until_parked();

    let landed = attached(dir.path());
    assert_eq!(landed.len(), 1, "one file landed: {landed:?}");
    let rel = landed[0].clone();
    assert!(
        rel.starts_with("attachments/2") && rel.ends_with(".png"),
        "named for the moment it arrived, not for the clipboard: {rel}"
    );
    assert_eq!(
        std::fs::read(dir.path().join(&rel)).unwrap(),
        PNG,
        "and the bytes are the picture, not a re-encoding of it"
    );

    let text = note_text(&window, cx);
    assert!(
        text.contains(&format!("![[{rel}]]")),
        "the embed is in the note, at the caret: {text}"
    );
    assert_eq!(status(&window, cx), format!("attached {rel}"));
}

/// The embed is an edit like any other: the note goes dirty, the autosave writes
/// it, and the file on disk carries the embed. A paste that only changed the
/// buffer would lose the picture the moment the tab closed.
#[gpui::test]
fn the_embed_a_paste_leaves_is_written_out_with_the_note(cx: &mut TestAppContext) {
    let (dir, window) = workspace(cx, &["Note.md"]);
    open_note(&window, cx, "Note.md");
    let clock = Clock(cx.executor());
    let cx = &mut VisualTestContext::from_window(window.into(), cx);

    put_picture(cx, ImageFormat::Png, PNG);
    cx.simulate_keystrokes("ctrl-shift-v");
    clock.pause(cx, Duration::from_millis(2_100));

    let landed = attached(dir.path());
    assert_eq!(landed.len(), 1);
    let on_disk = std::fs::read_to_string(dir.path().join("Note.md")).unwrap();
    assert!(
        on_disk.contains(&format!("![[{}]]", landed[0])),
        "the note on disk shows the picture: {on_disk}"
    );
}

/// A picture the app cannot draw is refused by name, and nothing is written:
/// keeping it would fill the vault with files that never show up anywhere.
#[gpui::test]
fn a_picture_the_app_cannot_show_is_refused_by_name(cx: &mut TestAppContext) {
    let (dir, window) = workspace(cx, &["Note.md"]);
    open_note(&window, cx, "Note.md");
    let cx = &mut VisualTestContext::from_window(window.into(), cx);

    put_picture(cx, ImageFormat::Tiff, PNG);
    cx.simulate_keystrokes("ctrl-shift-v");
    cx.run_until_parked();

    assert!(
        attached(dir.path()).is_empty(),
        "nothing was written for a format Shale cannot draw"
    );
    assert!(
        !note_text(&window, cx).contains("![["),
        "and no embed was left pointing at nothing"
    );
    let said = status(&window, cx);
    assert!(
        said.contains("not attached") && said.contains("image/tiff"),
        "the refusal names the format: {said}"
    );
}

/// A read-only note cannot take the embed, so it does not get the file either:
/// a vault holding a picture with no note claiming it is a mess nobody asked for.
#[gpui::test]
fn a_read_only_note_keeps_no_picture(cx: &mut TestAppContext) {
    let (dir, window) = workspace(cx, &["Note.md"]);
    open_note(&window, cx, "Note.md");
    let cx = &mut VisualTestContext::from_window(window.into(), cx);

    cx.simulate_keystrokes("space p");
    put_picture(cx, ImageFormat::Png, PNG);
    cx.simulate_keystrokes("ctrl-shift-v");
    cx.run_until_parked();

    assert!(
        attached(dir.path()).is_empty(),
        "the file was not written behind the read-only note's back"
    );
    let said = status(&window, cx);
    assert!(
        said.contains("not attached") && said.contains("read-only"),
        "{said}"
    );
}

/// The text paste is untouched by the new branch: the same key, the same words,
/// and no attachment folder appears on the way.
#[gpui::test]
fn text_still_pastes_as_text(cx: &mut TestAppContext) {
    let (dir, window) = workspace(cx, &["Note.md"]);
    open_note(&window, cx, "Note.md");
    let cx = &mut VisualTestContext::from_window(window.into(), cx);

    cx.write_to_clipboard(ClipboardItem::new_string("copied words".into()));
    cx.simulate_keystrokes("ctrl-shift-v");
    cx.run_until_parked();

    assert!(note_text(&window, cx).contains("copied words"));
    assert!(
        !dir.path().join("attachments").exists(),
        "a text paste makes no attachment folder"
    );
}

/// A program that copies a picture often leaves a text form beside it. The
/// reader pressed paste next to a caret in a note: the picture is what they
/// copied, so the picture wins.
#[gpui::test]
fn a_picture_wins_when_the_clipboard_carries_both(cx: &mut TestAppContext) {
    let (dir, window) = workspace(cx, &["Note.md"]);
    open_note(&window, cx, "Note.md");
    let cx = &mut VisualTestContext::from_window(window.into(), cx);

    cx.write_to_clipboard(ClipboardItem {
        entries: vec![
            ClipboardEntry::String(ClipboardString::new("a screenshot".into())),
            ClipboardEntry::Image(Image {
                format: ImageFormat::Png,
                bytes: PNG.to_vec(),
                id: 7,
            }),
        ],
    });
    cx.simulate_keystrokes("ctrl-shift-v");
    cx.run_until_parked();

    assert_eq!(attached(dir.path()).len(), 1, "the picture was kept");
    let text = note_text(&window, cx);
    assert!(text.contains("![["), "and the embed is what landed: {text}");
    assert!(
        !text.contains("a screenshot"),
        "the text form of the same clipboard is not also pasted: {text}"
    );
}

/// The embed goes on a line of its own — that is the shape the renderer draws as
/// a picture — and it goes below the caret rather than cutting the reader's
/// sentence in half.
#[gpui::test]
fn the_embed_lands_on_a_line_of_its_own_below_the_caret(cx: &mut TestAppContext) {
    let (dir, window) = workspace(cx, &["Note.md"]);
    open_note(&window, cx, "Note.md");
    let cx = &mut VisualTestContext::from_window(window.into(), cx);

    cx.simulate_keystrokes("i");
    cx.simulate_input("the caret is in a sentence");
    cx.simulate_keystrokes("escape 0 f i");
    put_picture(cx, ImageFormat::Png, PNG);
    cx.simulate_keystrokes("ctrl-shift-v");
    cx.run_until_parked();

    let landed = attached(dir.path());
    let expected = format!("![[{}]]", landed[0]);
    let text = note_text(&window, cx);
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(
        lines.first().copied(),
        Some("the caret is in a sentence"),
        "the sentence the caret was standing in is still one sentence: {text:?}"
    );
    assert_eq!(
        lines.get(1).copied(),
        Some(expected.as_str()),
        "the embed has the next line to itself: {text:?}"
    );
}

/// The window's refresh is not decoration: the note can only show a picture the
/// view knows is there, and the file is brand new when the embed lands.
#[gpui::test]
fn the_note_meets_the_file_it_just_took(cx: &mut TestAppContext) {
    let (dir, window) = workspace(cx, &["Note.md"]);
    open_note(&window, cx, "Note.md");
    let cx = &mut VisualTestContext::from_window(window.into(), cx);

    put_picture(cx, ImageFormat::Png, PNG);
    cx.simulate_keystrokes("ctrl-shift-v");
    cx.run_until_parked();

    let landed = attached(dir.path());
    let known = window
        .update(cx, |ws, _window, cx| {
            ws.editor()
                .unwrap()
                .read_with(cx, |editor, _cx| editor.attachment_paths())
        })
        .unwrap();
    assert!(
        known.contains(&landed[0]),
        "the view has the file its new embed points at: {landed:?} in {known:?}"
    );
}

/// A clipboard holding nothing is not an error and not a story: the key does
/// nothing, and no folder is made to prove it tried.
#[gpui::test]
fn an_empty_clipboard_pastes_nothing(cx: &mut TestAppContext) {
    let (dir, window) = workspace(cx, &["Note.md"]);
    open_note(&window, cx, "Note.md");
    let cx = &mut VisualTestContext::from_window(window.into(), cx);

    cx.write_to_clipboard(ClipboardItem { entries: vec![] });
    cx.simulate_keystrokes("ctrl-shift-v");
    cx.run_until_parked();

    assert!(!dir.path().join("attachments").exists());
    assert_eq!(
        note_text(&window, cx),
        std::fs::read_to_string(dir.path().join("Note.md")).unwrap()
    );
}
