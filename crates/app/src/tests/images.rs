//! A picture inside a sentence (roadmap P4.12 M4): the embed's source is hidden,
//! the picture is drawn in the room its source left, and the sentence flows around
//! the picture rather than under it.
//!
//! This is the form a picture arrives in when it comes from another editor: an
//! embed in the middle of prose, not a row of its own. The row keeps its text and
//! gains a picture, which means the wrap model and the paint have to agree about
//! how much room the picture takes — the promise these tests pin.
//!
//! The picture is a real one, encoded with the crate gpui decodes with. A fake
//! picture is refused by the asset loader, and the row would keep showing its
//! source for the wrong reason: the test would pass on the failure it is looking
//! for. gpui decodes on its own schedule, so the frame that asks for a picture is
//! not the frame that draws one; the helpers below pump until the picture is
//! there — bounded, so a picture that never arrives fails rather than hangs.

use std::time::Duration;

use gpui::{ImageFormat, Pixels, px};
// The app has a module named `image` too, and the glob below pulls it in: the crate
// is spelled with its leading `::` so the two cannot be confused.
use ::image::codecs::png::PngEncoder;
use ::image::{ExtendedColorType, ImageEncoder, ImageReader, Rgba, RgbaImage};

use crate::acts::FocusEditor;

use super::attachments::{attached, open_note, put_picture};
use super::*;

/// A real PNG, `w` by `h`, in one flat colour.
fn picture(w: u32, h: u32) -> Vec<u8> {
    let mut bytes = Vec::new();
    PngEncoder::new(&mut bytes)
        .write_image(
            RgbaImage::from_pixel(w, h, Rgba([0x20, 0x60, 0xa0, 0xff])).as_raw(),
            w,
            h,
            ExtendedColorType::Rgba8,
        )
        .expect("a flat colour encodes");
    bytes
}

/// The picture's own size, read back out of the bytes: the test measures the room
/// against what the file really is, not against what the encoder was asked for.
fn natural(bytes: &[u8]) -> (u32, u32) {
    let (w, h) = ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .expect("a guessable format")
        .into_dimensions()
        .expect("dimensions");
    (w, h)
}

/// The display line holding a buffer offset.
fn line_index(editor: &MarkdownEditor, offset: usize) -> usize {
    editor
        .display_ranges()
        .iter()
        .position(|(start, end)| offset >= *start && offset < *end)
        .expect("the offset is on a display line")
}

/// The painted text of the display line holding `offset`.
fn painted_line(
    window: &WindowHandle<Workspace>,
    cx: &mut VisualTestContext,
    offset: usize,
) -> String {
    window
        .update(cx, |ws, _window, cx| {
            let editor = ws.editor().unwrap();
            editor.read_with(cx, |editor, _cx| {
                let index = line_index(editor, offset);
                editor
                    .painted_text()
                    .get(index)
                    .cloned()
                    .unwrap_or_default()
            })
        })
        .unwrap()
}

/// The same, once the picture in that line has arrived.
///
/// The tell is the source being gone in full, not its `![[` markers being gone:
/// live preview hides the markers of a link on its own, so a frame before the
/// picture has decoded still spells out the picture's name.
fn painted_line_with_picture(
    window: &WindowHandle<Workspace>,
    cx: &mut VisualTestContext,
    offset: usize,
) -> String {
    for _ in 0..50 {
        cx.run_until_parked();
        let painted = painted_line(window, cx, offset);
        if !painted.contains("![[") && !painted.contains(".png") {
            return painted;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    painted_line(window, cx, offset)
}

/// The x of a buffer offset on the display line that holds it, measured from that
/// line's left edge. A missing measurement is a failure rather than a skip: an
/// offset that is not painted at all is one of the bugs these tests look for.
fn x_of(window: &WindowHandle<Workspace>, cx: &mut VisualTestContext, offset: usize) -> Pixels {
    window
        .update(cx, |ws, _window, cx| {
            let editor = ws.editor().unwrap();
            editor.read_with(cx, |editor, _cx| {
                let index = line_index(editor, offset);
                editor
                    .x_for_offset(index, offset)
                    .expect("the offset is painted")
            })
        })
        .unwrap()
}

/// A picture in the vault and a note that embeds it in the middle of a sentence.
///
/// The picture arrives by paste, which is also what puts the file on the attachment
/// list the next note resolves its embed against. The embed sits on the note's
/// **second** row on purpose: the caret lands at the top of a freshly opened note,
/// and the row the caret is on is drawn as its source, so a picture on the first row
/// would never be drawn at all.
fn note_with_a_picture_in_it(
    dir: &std::path::Path,
    window: &WindowHandle<Workspace>,
    cx: &mut VisualTestContext,
) -> (String, usize) {
    open_note(window, cx, "Note.md");
    put_picture(cx, ImageFormat::Png, &picture(40, 60));
    cx.simulate_keystrokes("ctrl-shift-v");
    cx.run_until_parked();
    let landed = attached(dir).remove(0);

    let line = format!("the wall: ![[{landed}]] and back again");
    std::fs::write(
        dir.join("Wall.md"),
        format!("the caret rests here\n{line}\n"),
    )
    .unwrap();
    open_note(window, cx, "Wall.md");
    // Opening a second note puts it on screen but leaves the window's focus where it
    // was, and a keystroke goes wherever the focus is.
    window
        .update(cx, |ws, window, cx| {
            ws.focus_editor(&FocusEditor, window, cx)
        })
        .unwrap();
    cx.run_until_parked();
    let start = "the caret rests here\n".len();
    (line, start)
}

/// The room an embedded picture takes is the picture's width, not its source's:
/// the text after the picture stands one picture along, and the line has grown to
/// the picture's height.
#[gpui::test]
fn a_picture_inside_a_sentence_takes_the_room_of_its_source(cx: &mut TestAppContext) {
    let (dir, window) = workspace(cx, &["Note.md"]);
    let cx = &mut VisualTestContext::from_window(window.into(), cx);
    let (line, start) = note_with_a_picture_in_it(dir.path(), &window, cx);

    let embed = line.find("![").unwrap();
    let after = line.find(" and").unwrap();
    let painted = painted_line_with_picture(&window, cx, start + after);
    assert!(
        painted.ends_with("and back again") && !painted.contains("png"),
        "the row shows the picture's room, not its source: {painted:?}"
    );

    let bytes = picture(40, 60);
    let (wide, tall) = natural(&bytes);
    let x_start = x_of(&window, cx, start);
    let x_room = x_of(&window, cx, start + embed);
    let x_after = x_of(&window, cx, start + after);

    // The picture's own size in the units the editor lays out in: gpui reports an
    // image in device pixels, and the editor divides by the display's scale.
    let scale = window
        .update(cx, |_ws, window, _cx| window.scale_factor())
        .unwrap();
    let (wide, tall) = (wide as f32 / scale, tall as f32 / scale);

    // One character cell, measured from the sentence in front of the picture
    // rather than assumed: `embed` bytes of text occupy that much ground.
    let cell = f32::from(x_room - x_start) / embed as f32;
    let room = f32::from(x_after - x_room);
    assert!(
        (room - wide).abs() <= cell,
        "the room is the picture's width ({wide}px), not its source's: {room}px"
    );

    // The line has grown to the picture's height: the row below it stands a
    // picture's height lower than it would for a line of text.
    let origins = window
        .update(cx, |ws, _w, cx| {
            ws.editor()
                .unwrap()
                .read_with(cx, |e, _| e.painted_origins())
        })
        .unwrap();
    let gap = f32::from(origins[2]) - f32::from(origins[1]);
    assert!(
        gap >= tall,
        "the line the picture sits in is as tall as the picture ({tall}px): {gap}px"
    );
}

/// The same row with the caret on it shows its source again — the picture is a
/// paint decision, and the row the reader is editing stays editable.
#[gpui::test]
fn the_picture_in_a_sentence_comes_back_to_its_source_under_the_caret(cx: &mut TestAppContext) {
    let (dir, window) = workspace(cx, &["Note.md"]);
    let cx = &mut VisualTestContext::from_window(window.into(), cx);
    let (line, start) = note_with_a_picture_in_it(dir.path(), &window, cx);
    let after = line.find(" and").unwrap();

    // The caret is on the row above, so the picture is drawn.
    let painted = painted_line_with_picture(&window, cx, start + after);
    assert!(
        painted.ends_with("and back again") && !painted.contains("png"),
        "the row away from the caret is a picture: {painted:?}"
    );
    let with_picture = f32::from(x_of(&window, cx, start + after));

    // The caret moves onto the row: the picture becomes its source again, and the
    // text after it moves right, because a path names more room than a picture.
    cx.simulate_keystrokes("j");
    cx.run_until_parked();
    let painted = painted_line(&window, cx, start + after);
    assert!(
        painted.contains("![[") && painted.ends_with("and back again"),
        "the row under the caret is editable text: {painted:?}"
    );
    let with_source = f32::from(x_of(&window, cx, start + after));
    assert!(
        with_source > with_picture,
        "the source takes more room than the picture: {with_source}px against \
         {with_picture}px"
    );
    assert!(
        with_picture >= f32::from(px(40.)),
        "and the picture still stands its own width into the line: {with_picture}px"
    );
}
