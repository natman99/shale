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

use gpui::{ClipboardEntry, ClipboardItem, ClipboardString, Image, ImageFormat, InputEvent};

use super::*;

/// Bytes long enough to be a picture and short enough to read in a failure.
/// Nothing here decodes them: capture stores what it is handed, and the
/// renderer's problem with a fake picture is a separate promise.
const PNG: &[u8] = b"\x89PNG\r\n\x1a\n a picture as far as this test is concerned";

/// Put a picture on the clipboard the way another program would.
pub(crate) fn put_picture(cx: &mut VisualTestContext, format: ImageFormat, bytes: &[u8]) {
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
pub(crate) fn attached(dir: &std::path::Path) -> Vec<String> {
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
pub(crate) fn open_note(window: &WindowHandle<Workspace>, cx: &mut TestAppContext, name: &str) {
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

/// Carry files onto the note and let go, the way a file manager would: the window
/// is told they entered, then that they were dropped. The point is well inside the
/// note's column — clear of the tree panel on the left and the tab bar above it.
fn drop_on_note(cx: &mut VisualTestContext, paths: &[std::path::PathBuf]) {
    // Parked first: a drop is placed by hit-testing what the window last painted,
    // so a keystroke whose redraw has not happened yet leaves the pointer over
    // nothing.
    cx.run_until_parked();
    drop_on_note_at(cx, paths, (600., 400.));
}

fn drop_on_note_at(cx: &mut VisualTestContext, paths: &[std::path::PathBuf], at: (f32, f32)) {
    let position = gpui::point(gpui::px(at.0), gpui::px(at.1));
    let carry = |paths: &[std::path::PathBuf]| gpui::ExternalPaths(paths.iter().cloned().collect());
    // A pointer move first: gpui refuses a hit test for a window whose last input
    // was the keyboard, and a drag from a file manager always arrives with the
    // pointer already moving.
    cx.simulate_mouse_move(
        position,
        gpui::MouseButton::Left,
        gpui::Modifiers::default(),
    );
    cx.run_until_parked();

    // The window and the app, not the workspace entity: dispatching an input event
    // re-enters the workspace's own update, and gpui refuses that as a borrow.
    cx.update(|window, cx| {
        window.dispatch_event(
            gpui::FileDropEvent::Entered {
                position,
                paths: carry(paths),
            }
            .to_platform_input(),
            cx,
        );
        window.dispatch_event(
            gpui::FileDropEvent::Submit { position }.to_platform_input(),
            cx,
        );
    });
    cx.run_until_parked();
}

/// A picture written down the road and dragged onto the note is captured by the
/// same rule a pasted one is — same folder, same name shape — and the note asks
/// for it. The pointer chose which note; the caret decides the line.
#[gpui::test]
fn a_picture_dropped_on_the_note_is_attached(cx: &mut TestAppContext) {
    let (dir, window) = workspace(cx, &["Note.md"]);
    open_note(&window, cx, "Note.md");
    let cx = &mut VisualTestContext::from_window(window.into(), cx);

    let outside = tempfile::tempdir().unwrap();
    let src = outside.path().join("map-of-the-keep.png");
    std::fs::write(&src, PNG).unwrap();
    drop_on_note(cx, &[src]);

    let landed = attached(dir.path());
    assert_eq!(
        landed.len(),
        1,
        "the dropped picture is in the vault's attachment folder: {landed:?}"
    );
    assert!(
        landed[0].contains("map-of-the-keep"),
        "the file keeps the name its reader gave it: {landed:?}"
    );
    assert!(
        note_text(&window, cx).contains(&format!("![[{}]]", landed[0])),
        "the note asks for the file it just took: {:?}",
        note_text(&window, cx)
    );
    assert_eq!(status(&window, cx), format!("attached {}", landed[0]));
}

/// A file the note cannot draw is skipped out loud. The reader dropped it on
/// purpose, and a status line that says nothing reads as a successful drop.
#[gpui::test]
fn a_file_the_note_cannot_draw_is_skipped_out_loud(cx: &mut TestAppContext) {
    let (dir, window) = workspace(cx, &["Note.md"]);
    open_note(&window, cx, "Note.md");
    let cx = &mut VisualTestContext::from_window(window.into(), cx);

    let outside = tempfile::tempdir().unwrap();
    let src = outside.path().join("spreadsheet.csv");
    std::fs::write(&src, b"a,b,c").unwrap();
    drop_on_note(cx, &[src]);

    assert!(
        attached(dir.path()).is_empty(),
        "nothing was filed for a file Shale cannot draw"
    );
    assert!(
        !note_text(&window, cx).contains("![["),
        "the note did not ask for a file it cannot show"
    );
    let said = status(&window, cx);
    assert!(
        said.contains("skipped 1 file"),
        "the skip is said, not swallowed: {said:?}"
    );
}

/// A drop belongs to the pane the pointer was over, not the pane that happens to
/// have the keyboard: in a split, the left half taking a picture is the left
/// half's note that gains the embed.
#[gpui::test]
fn a_drop_lands_in_the_pane_under_the_pointer(cx: &mut TestAppContext) {
    let (dir, window) = workspace(cx, &["Left.md", "Right.md"]);
    window
        .update(cx, |ws, _window, cx| {
            ws.open_note(&std::path::PathBuf::from("Left.md"), cx)
        })
        .unwrap();
    cx.run_until_parked();
    let cx = &mut VisualTestContext::from_window(window.into(), cx);
    cx.simulate_keystrokes("ctrl-w v");
    cx.run_until_parked();
    window
        .update(cx, |ws, _window, cx| {
            ws.open_note(&std::path::PathBuf::from("Right.md"), cx)
        })
        .unwrap();
    cx.run_until_parked();

    let outside = tempfile::tempdir().unwrap();
    let src = outside.path().join("banner.png");
    std::fs::write(&src, PNG).unwrap();
    // The left pane, while the keyboard sits in the right one.
    window
        .update(cx, |ws, _window, cx| {
            ws.attach_dropped(0, &[src], cx);
        })
        .unwrap();
    cx.run_until_parked();

    let landed = attached(dir.path());
    assert_eq!(landed.len(), 1, "the picture was captured: {landed:?}");
    let embed = format!("![[{}]]", landed[0]);
    let in_left = window
        .update(cx, |ws, _window, cx| ws.pane_buffer_text(0, cx))
        .unwrap();
    let in_right = window
        .update(cx, |ws, _window, cx| ws.pane_buffer_text(1, cx))
        .unwrap();
    assert!(
        in_left.contains(&embed),
        "the left note took the drop: {in_left:?}"
    );
    assert!(
        !in_right.contains(&embed),
        "the right note did not: {in_right:?}"
    );
}

/// A read-only note refuses a drop exactly as it refuses a paste: the file would
/// be real, and the note would have no way to ask for it.
#[gpui::test]
fn a_read_only_note_takes_no_dropped_picture(cx: &mut TestAppContext) {
    let (dir, window) = workspace(cx, &["Note.md"]);
    open_note(&window, cx, "Note.md");
    let cx = &mut VisualTestContext::from_window(window.into(), cx);

    cx.simulate_keystrokes("space p");
    let outside = tempfile::tempdir().unwrap();
    let src = outside.path().join("keep-map.png");
    std::fs::write(&src, PNG).unwrap();
    drop_on_note(cx, &[src]);

    assert!(
        attached(dir.path()).is_empty(),
        "the file was not written behind the read-only note's back"
    );
    let said = status(&window, cx);
    assert!(said.contains("read-only"), "{said}");
}

// ---------------------------------------------------------------- M5: the folder the vault names

/// What a folder of the vault holds, vault-relative. The `attached` helper above
/// reads the default folder; a test about a *named* folder has to read the folder
/// the config named, or it passes by looking in the wrong place.
fn attached_under(dir: &std::path::Path, folder: &str) -> Vec<String> {
    let mut found: Vec<String> = std::fs::read_dir(dir.join(folder))
        .ok()
        .into_iter()
        .flatten()
        .filter_map(|entry| entry.ok())
        .filter(|entry| entry.path().is_file())
        .map(|entry| format!("{folder}/{}", entry.file_name().to_string_lossy()))
        .collect();
    found.sort();
    found
}

/// A vault that names its own attachment folder gets the file **there**, and the
/// embed spells that path — the folder is one decision, told once, and both the
/// file and the note repeat it (roadmap P4.12 M5).
#[gpui::test]
fn a_configured_folder_is_where_a_pasted_picture_lands(cx: &mut TestAppContext) {
    let mut config = test_config();
    config.index.enabled = false;
    config.attachments.folder = "assets/pics".to_string();
    let (dir, window) = workspace_with(cx, &["Note.md"], config);
    open_note(&window, cx, "Note.md");
    let cx = &mut VisualTestContext::from_window(window.into(), cx);

    put_picture(cx, ImageFormat::Png, PNG);
    cx.simulate_keystrokes("ctrl-shift-v");
    cx.run_until_parked();

    let landed = attached_under(dir.path(), "assets/pics");
    assert_eq!(
        landed.len(),
        1,
        "the file landed in the named folder: {landed:?}"
    );
    assert!(
        attached(dir.path()).is_empty(),
        "and not in the default folder as well"
    );
    let rel = landed[0].clone();
    assert!(
        note_text(&window, cx).contains(&format!("![[{rel}]]")),
        "the embed spells the folder the file is actually in: {:?}",
        note_text(&window, cx)
    );
    assert_eq!(status(&window, cx), format!("attached {rel}"));
}

/// The same folder answers a drop as answers a paste: one config key, one answer,
/// whichever way the picture arrived.
#[gpui::test]
fn a_configured_folder_catches_a_dropped_picture_too(cx: &mut TestAppContext) {
    let mut config = test_config();
    config.index.enabled = false;
    config.attachments.folder = "pics".to_string();
    let (dir, window) = workspace_with(cx, &["Note.md"], config);
    open_note(&window, cx, "Note.md");
    let cx = &mut VisualTestContext::from_window(window.into(), cx);

    let outside = tempfile::tempdir().unwrap();
    let src = outside.path().join("keep-map.png");
    std::fs::write(&src, PNG).unwrap();
    drop_on_note(cx, &[src]);

    let landed = attached_under(dir.path(), "pics");
    assert_eq!(landed.len(), 1, "the drop honored the folder: {landed:?}");
    assert!(
        note_text(&window, cx).contains(&format!("![[{}]]", landed[0])),
        "and the embed spells it: {:?}",
        note_text(&window, cx)
    );
}

/// A folder the vault cannot write — a dot-folder, which is where Shale keeps its
/// own files — is said at the paste that tried to use it. The config is not
/// silently repaired at the door: the reader gets the sentence where the key was
/// pressed, and nothing is written anywhere.
#[gpui::test]
fn a_folder_that_cannot_be_written_is_said_at_the_paste(cx: &mut TestAppContext) {
    let mut config = test_config();
    config.index.enabled = false;
    config.attachments.folder = ".shale/pics".to_string();
    let (dir, window) = workspace_with(cx, &["Note.md"], config);
    open_note(&window, cx, "Note.md");
    let cx = &mut VisualTestContext::from_window(window.into(), cx);

    put_picture(cx, ImageFormat::Png, PNG);
    cx.simulate_keystrokes("ctrl-shift-v");
    cx.run_until_parked();

    assert!(
        attached(dir.path()).is_empty(),
        "nothing landed in the default folder instead"
    );
    assert!(
        !dir.path().join(".shale/pics").exists(),
        "and nothing was written into the dot-folder"
    );
    let text = note_text(&window, cx);
    assert!(
        !text.contains("![[["),
        "and the note gained no embed: {text:?}"
    );
    let said = status(&window, cx);
    assert!(
        said.contains("not attached"),
        "the paste said why it did not happen: {said}"
    );
}

/// The graph half of M5: a captured picture is a **file the vault owns**, so the
/// next graph scan draws it as an attachment node with the note that asked for it
/// on the edge — not a ghost, and not missing. The chain is the whole point:
/// capture wrote the file, `note_captured` refreshed the file list, and the scan
/// read the embed off the saved note.
#[gpui::test]
fn a_captured_picture_joins_the_graph_as_an_attachment(cx: &mut TestAppContext) {
    let (dir, window) = workspace(cx, &["Note.md"]);
    open_note(&window, cx, "Note.md");
    let clock = Clock(cx.executor());
    let cx = &mut VisualTestContext::from_window(window.into(), cx);

    put_picture(cx, ImageFormat::Png, PNG);
    cx.simulate_keystrokes("ctrl-shift-v");
    // Autosave writes the note, so the embed the paste inserted is on disk for
    // the scan to read.
    clock.pause(cx, Duration::from_millis(2_100));

    let landed = attached(dir.path());
    assert_eq!(landed.len(), 1, "the picture was captured: {landed:?}");

    window
        .update(cx, |ws, _window, cx| ws.open_graph_now(cx))
        .unwrap();
    cx.run_until_parked();

    let node = window
        .update(cx, |ws, _window, _cx| ws.graph_node(&landed[0]))
        .unwrap();
    assert_eq!(
        node,
        Some((shale_core::graph::NodeKind::Attachment, 1)),
        "the picture is an attachment node joined to the note that asked for it"
    );
    assert!(
        std::fs::read_to_string(dir.path().join("Note.md"))
            .unwrap()
            .contains(&format!("![[{}]]", landed[0])),
        "the edge is real because the embed is on disk"
    );
}
