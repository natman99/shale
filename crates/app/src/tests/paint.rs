//! Tests for what a frame paints: soft wrap and its break points, live-preview
//! hiding, markdown styling and the table grid.

use super::*;

/// Soft wrap: a long row must break into several display lines, and `j`
/// has to step across them (neovim-style) even though it is one buffer row.
#[gpui::test]
fn soft_wrap_steps_across_display_lines(cx: &mut TestAppContext) {
    cx.update(|cx| cx.bind_keys(keybindings()));

    let editor = cx.add_window(|_window, cx| MarkdownEditor::new(cx));
    let cx = &mut VisualTestContext::from_window(editor.into(), cx);
    editor
        .update(cx, |editor, window, cx| {
            editor.set_text("word ".repeat(200), cx);
            let focus = editor.focus_handle(cx);
            window.focus(&focus, cx);
        })
        .unwrap();

    // The first frame has no measured width yet, so paint twice.
    for _ in 0..2 {
        cx.update(|window, cx| window.draw(cx).clear(cx));
    }
    let (rows, displays) = editor
        .read_with(cx, |editor, _cx| {
            (editor.line_count(), editor.display_line_count())
        })
        .unwrap();
    assert_eq!(rows, 1, "the note is a single buffer row");
    // 1000 characters at ~150 chars per line in a maximized test window.
    assert!(
        (4..=12).contains(&displays),
        "a long row should wrap into a sensible number of display lines, got {displays}"
    );

    cx.simulate_keystrokes("j");
    let (row, col) = editor
        .read_with(cx, |editor, _cx| editor.cursor_position())
        .unwrap();
    assert_eq!(row, 0, "still the same buffer row");
    assert!(
        (40..1000).contains(&col),
        "j should land on the next display line, got col {col}"
    );
}

/// Diagnostic: compare the wrap model against what shaping actually
/// produces, to see whether painted segments overflow the wrap width.
#[gpui::test]
fn wrap_model_versus_shaped_widths(cx: &mut TestAppContext) {
    cx.update(|cx| cx.bind_keys(keybindings()));

    let editor = cx.add_window(|_window, cx| MarkdownEditor::new(cx));
    let cx = &mut VisualTestContext::from_window(editor.into(), cx);
    editor
        .update(cx, |editor, window, cx| {
            editor.set_text(
                "The quick brown fox jumps over the lazy dog. ".repeat(20),
                cx,
            );
            let focus = editor.focus_handle(cx);
            window.focus(&focus, cx);
        })
        .unwrap();
    for _ in 0..2 {
        cx.update(|window, cx| window.draw(cx).clear(cx));
    }

    let (ranges, width, text) = editor
        .read_with(cx, |editor, _cx| {
            (editor.display_ranges(), editor.wrap_width(), editor.text())
        })
        .unwrap();
    let painted = editor
        .read_with(cx, |editor, _cx| editor.painted_lines())
        .unwrap();

    cx.update(|window, _cx| {
        let ts = window.text_system();
        let shaped = |s: &str| {
            let run = gpui::TextRun {
                len: s.len(),
                font: gpui::font("monospace"),
                color: gpui::black(),
                background_color: None,
                underline: None,
                strikethrough: None,
            };
            ts.shape_line(
                s.to_string().into(),
                px(editor::DEFAULT_FONT_SIZE),
                &[run],
                None,
            )
            .width()
        };
        println!("wrap width = {width:?}; display lines = {}", ranges.len());
        println!("painted lines from the last paint ({}):", painted.len());
        let mut overflow = 0;
        for (s, e, w) in &painted {
            let expected = shaped(&text[*s..*e]);
            if *w > width {
                overflow += 1;
            }
            let flag = if *w == expected { "ok" } else { "MISMATCH" };
            println!("  bytes {s}..{e} painted {w:?} vs monospace {expected:?} {flag}");
        }
        assert_eq!(overflow, 0, "no painted segment may exceed the wrap width");
    });
}

/// The wrap model must stay accurate for the text a markdown note actually
/// contains: tabs, accents, CJK (which wrap without spaces) and emoji.
#[gpui::test]
fn wrap_stays_accurate_for_tabs_and_unicode(cx: &mut TestAppContext) {
    cx.update(|cx| cx.bind_keys(keybindings()));

    let editor = cx.add_window(|_window, cx| MarkdownEditor::new(cx));
    let cx = &mut VisualTestContext::from_window(editor.into(), cx);
    editor
        .update(cx, |editor, window, cx| {
            editor.set_text(
                "indented\tcode\tand héllo wörld 你好世界 🎉 emoji ".repeat(30),
                cx,
            );
            let focus = editor.focus_handle(cx);
            window.focus(&focus, cx);
        })
        .unwrap();
    for _ in 0..2 {
        cx.update(|window, cx| window.draw(cx).clear(cx));
    }

    let (ranges, width, text) = editor
        .read_with(cx, |editor, _cx| {
            (editor.display_ranges(), editor.wrap_width(), editor.text())
        })
        .unwrap();
    let painted = editor
        .read_with(cx, |editor, _cx| editor.painted_lines())
        .unwrap();
    assert_eq!(ranges.len(), painted.len(), "model and paint agree");
    // The buffer's display-line index space must be the painted one, or the
    // cursor and `j`/`k` land on a different row than the user sees.
    for (model, paint) in ranges.iter().zip(&painted) {
        assert_eq!(
            (model.0, model.1),
            (paint.0, paint.1),
            "the buffer's display lines must be exactly the painted ones"
        );
    }

    cx.update(|window, _cx| {
        let ts = window.text_system();
        let shaped = |s: &str| {
            let run = gpui::TextRun {
                len: s.len(),
                font: gpui::font("monospace"),
                color: gpui::black(),
                background_color: None,
                underline: None,
                strikethrough: None,
            };
            ts.shape_line(
                s.to_string().into(),
                px(editor::DEFAULT_FONT_SIZE),
                &[run],
                None,
            )
            .width()
        };
        let mut widest = px(0.);
        for (i, (s, e, w)) in painted.iter().enumerate() {
            widest = widest.max(*w);
            assert!(
                *w <= width,
                "display line {i} is {w:?} wide, over the {width:?} wrap width"
            );
            // The painted line must measure exactly what the wrapper measured
            // for the same bytes, or the break points drift away from what
            // the user sees.
            assert_eq!(
                *w,
                shaped(&text[*s..*e]),
                "display line {i} was painted at a different width than the wrap model measured"
            );
        }
        println!(
            "{} display lines, widest {widest:?} of {width:?}",
            painted.len()
        );
        // Every character must be reachable: the segments have to tile the row.
        let ranges2 = ranges.clone();
        assert_eq!(ranges2.first().unwrap().0, 0);
        assert_eq!(ranges2.last().unwrap().1, text.len());
        for pair in ranges2.windows(2) {
            assert_eq!(pair[0].1, pair[1].0, "segments must tile the row");
        }
    });
}

/// Soft wrap must break at the **text column**, not at the scroller's full width.
/// The scroller carries the note's gutter as left padding, so the column starts a
/// gutter in from its left edge and ends at its right edge; measuring the wrap
/// against the scroller's own width let a row run a gutter's worth past the column,
/// where the pane's rule and the window's edge cut its last characters. The tell is
/// a painted line wider than the strip it was painted into.
#[gpui::test]
fn a_wrapped_row_stays_inside_the_text_column(cx: &mut TestAppContext) {
    cx.update(|cx| cx.bind_keys(keybindings()));

    let editor = cx.add_window(|_window, cx| MarkdownEditor::new(cx));
    let cx = &mut VisualTestContext::from_window(editor.into(), cx);
    editor
        .update(cx, |editor, window, cx| {
            // An unbreakable row: a wrapper that can only break at a space stops
            // a little short of the width it was given, and a fixture that stops
            // short by more than the gutter cannot tell "measured the column" from
            // "measured the scroller". A solid run is cut by the wrapper exactly at
            // the width it measured, which is what makes the overhang visible.
            editor.set_text("x".repeat(400), cx);
            let focus = editor.focus_handle(cx);
            window.focus(&focus, cx);
        })
        .unwrap();
    for _ in 0..2 {
        cx.update(|window, cx| window.draw(cx).clear(cx));
    }

    let (width, painted) = editor
        .read_with(cx, |editor, _cx| {
            (editor.wrap_width(), editor.painted_lines())
        })
        .unwrap();
    assert!(
        painted.len() > 1,
        "the fixture must actually wrap, got {} display lines",
        painted.len()
    );
    for (i, (s, e, w)) in painted.iter().enumerate() {
        assert!(
            *w <= width,
            "display line {i} (bytes {s}..{e}) is {w:?} wide, over the {width:?} the model broke at"
        );
        // The strip the line was painted into is the text column. A row measured
        // against the scroller's full width lands wider than the strip that holds
        // it, and the overhang is what the pane's rule and the window's edge cut.
        let (l, r) = editor
            .read_with(cx, |editor, _cx| editor.hit_line_x(i))
            .unwrap()
            .unwrap();
        assert!(
            *w <= r - l,
            "display line {i} is {w:?} wide but was painted into a {:?} strip: the row \
             runs past the text column and the pane's rule cuts its last characters",
            r - l
        );
    }
}

/// The band is the block's shape, and the shape has to answer for the parser's block:
/// it covers the fences and the blank row between the keys, and stops at the block's
/// edge. A thematic break further down the note — the same three dashes, painted the
/// same punctuation colour — gets no band, because it is not a block.
#[gpui::test]
fn the_properties_band_covers_the_block_and_nothing_else(cx: &mut TestAppContext) {
    cx.update(|cx| cx.bind_keys(keybindings()));
    let editor = cx.add_window(|_window, cx| MarkdownEditor::new(cx));
    let cx = &mut VisualTestContext::from_window(editor.into(), cx);
    let note = crate::note::Note::from_text(
        "---\ncr: 3\n\ntags: [a]\n---\n# Goblin\n\nA rule:\n\n---\n\nBody\n".to_string(),
    );
    editor
        .update(cx, |editor, _window, cx| editor.set_note(note, cx))
        .unwrap();
    for _ in 0..2 {
        cx.update(|window, cx| window.draw(cx).clear(cx));
    }
    let rows = editor
        .read_with(cx, |editor, _cx| editor.frontmatter_rows())
        .unwrap();
    let banded: Vec<usize> = rows
        .iter()
        .filter(|(_, band, ..)| *band)
        .map(|(row, ..)| *row)
        .collect();
    assert_eq!(
        banded,
        vec![0, 1, 2, 3, 4],
        "the band covers both fences and the blank row between the keys"
    );
    assert!(
        rows[0].2,
        "the boundary's top edge goes on the block's first row"
    );
    assert!(
        rows[4].3,
        "and its bottom edge on the block's last row, not the last key row"
    );
    assert!(
        rows.iter().skip(5).all(|(_, band, ..)| !*band),
        "the thematic break further down is not a block"
    );
}

/// A properties block folds from either fence, and the caret stays where it was: the
/// click is about the block, not about where to type. The marker rides the opening
/// fence, because a closed block is one row and not a block with a dangling edge.
#[gpui::test]
fn a_properties_block_folds_from_either_fence(cx: &mut TestAppContext) {
    cx.update(|cx| cx.bind_keys(keybindings()));
    let editor = cx.add_window(|_window, cx| MarkdownEditor::new(cx));
    let cx = &mut VisualTestContext::from_window(editor.into(), cx);
    let text = "---\ncr: 3\ntags: [a]\n---\n# Goblin\n\nBody\n";
    editor
        .update(cx, |editor, _window, cx| {
            editor.set_note(crate::note::Note::from_text(text.to_string()), cx)
        })
        .unwrap();
    for _ in 0..2 {
        cx.update(|window, cx| window.draw(cx).clear(cx));
    }

    fn click(cx: &mut VisualTestContext, at: gpui::Point<gpui::Pixels>) {
        cx.simulate_mouse_down(at, gpui::MouseButton::Left, gpui::Modifiers::default());
        cx.simulate_mouse_up(at, gpui::MouseButton::Left, gpui::Modifiers::default());
        cx.run_until_parked();
        for _ in 0..2 {
            cx.update(|window, cx| window.draw(cx).clear(cx));
        }
    }

    fn fence(
        cx: &mut VisualTestContext,
        editor: &gpui::WindowHandle<MarkdownEditor>,
        index: usize,
    ) -> gpui::Point<gpui::Pixels> {
        let (top, bottom) = editor
            .read_with(cx, |editor, _cx| editor.hit_line_edges(index))
            .unwrap()
            .unwrap();
        let (left, _) = editor
            .read_with(cx, |editor, _cx| editor.hit_line_x(index))
            .unwrap()
            .unwrap();
        gpui::point(left + gpui::px(1.), (top + bottom) / 2.)
    }

    // The caret goes to the last row, where no fold can move it, so the click can be
    // shown to leave it exactly where it was.
    cx.simulate_keystrokes("escape G");
    let caret = editor
        .read_with(cx, |editor, _cx| editor.cursor_position())
        .unwrap();

    let at = fence(cx, &editor, 0);
    click(cx, at);
    let painted = editor
        .read_with(cx, |editor, _cx| editor.painted_text())
        .unwrap();
    assert_eq!(
        painted.len(),
        5,
        "the block's three inner rows went away: {painted:?}"
    );
    let markers = editor
        .read_with(cx, |editor, _cx| editor.painted_fold_markers())
        .unwrap();
    assert_eq!(
        markers.len(),
        1,
        "the opening fence carries the marker: {markers:?}"
    );
    assert!(
        markers[0].1.contains('3'),
        "and it counts the rows it hides, like every other fold: {:?}",
        markers[0].1
    );
    assert_eq!(
        editor
            .read_with(cx, |editor, _cx| editor.cursor_position())
            .unwrap(),
        caret,
        "and the caret stayed put"
    );

    // The marker opens it again.
    let (index, x0, x1) = editor
        .read_with(cx, |editor, _cx| editor.fold_marker_bounds())
        .unwrap()
        .remove(0);
    let (top, bottom) = editor
        .read_with(cx, |editor, _cx| editor.hit_line_edges(index))
        .unwrap()
        .unwrap();
    click(cx, gpui::point((x0 + x1) / 2., (top + bottom) / 2.));
    let painted = editor
        .read_with(cx, |editor, _cx| editor.painted_text())
        .unwrap();
    assert_eq!(painted.len(), 8, "the block came back: {painted:?}");

    // And the closing fence is a handle too.
    let at = fence(cx, &editor, 3);
    click(cx, at);
    let painted = editor
        .read_with(cx, |editor, _cx| editor.painted_text())
        .unwrap();
    assert_eq!(
        painted.len(),
        5,
        "clicking the bottom fence folded the same block: {painted:?}"
    );

    // The keys say the same thing as the mouse: the block is a region like any other,
    // so `zc`/`zo` on a fence row and `zM` reach it without a rule of their own.
    cx.simulate_keystrokes("escape gg z o");
    let painted = editor
        .read_with(cx, |editor, _cx| editor.painted_text())
        .unwrap();
    assert_eq!(painted.len(), 8, "`zo` on the fence opened it: {painted:?}");
    cx.simulate_keystrokes("z c");
    let painted = editor
        .read_with(cx, |editor, _cx| editor.painted_text())
        .unwrap();
    assert_eq!(painted.len(), 5, "`zc` on the fence closed it: {painted:?}");
    cx.simulate_keystrokes("z M");
    let painted = editor
        .read_with(cx, |editor, _cx| editor.painted_text())
        .unwrap();
    assert_eq!(
        painted.len(),
        2,
        "`zM` folds the block along with the sections: {painted:?}"
    );
}

/// Both fences of a properties block wear the block's colour. The dashes are the
/// block's edges, and a block whose top edge is ordinary text and whose bottom edge is
/// not reads as a block with one edge — which is what the user saw.
#[gpui::test]
fn both_properties_fences_wear_the_block_colour(cx: &mut TestAppContext) {
    cx.update(|cx| cx.bind_keys(keybindings()));
    let editor = cx.add_window(|_window, cx| MarkdownEditor::new(cx));
    let cx = &mut VisualTestContext::from_window(editor.into(), cx);
    let text = "---\ncr: 3\ntags: [a]\n---\n# Goblin\n";
    editor
        .update(cx, |editor, _window, cx| {
            editor.set_note(crate::note::Note::from_text(text.to_string()), cx)
        })
        .unwrap();
    for _ in 0..2 {
        cx.update(|window, cx| window.draw(cx).clear(cx));
    }
    let colours = editor
        .read_with(cx, |editor, _cx| editor.painted_run_colours())
        .unwrap();
    let fence: gpui::Hsla = gpui::rgb(
        crate::theme::RunStyle::for_style(
            shale_core::mdstyle::Style::FrontmatterFence,
            &shale_core::theme::Palette::DARK,
        )
        .color,
    )
    .into();
    let coloured = |row: usize| {
        colours
            .iter()
            .any(|(index, _, _, colour)| *index == row && *colour == fence)
    };
    let painted = |row: usize| {
        colours
            .iter()
            .filter(|(index, ..)| *index == row)
            .map(|(_, start, end, colour)| (format!("{:?}", &text[*start..*end]), *colour))
            .collect::<Vec<_>>()
    };
    assert!(
        coloured(0),
        "the opening fence is coloured; it painted {:?}",
        painted(0)
    );
    assert!(
        coloured(3),
        "and so is the closing one; it painted {:?}",
        painted(3)
    );
}

/// A block that was never closed is the most important fact on the page: the note has
/// no properties, and the reader has to be told. The band stays — those rows are the
/// block the author opened — and the boundary takes the error colour.
#[gpui::test]
fn a_block_that_never_closes_keeps_its_band_and_takes_the_error_colour(cx: &mut TestAppContext) {
    cx.update(|cx| cx.bind_keys(keybindings()));
    let editor = cx.add_window(|_window, cx| MarkdownEditor::new(cx));
    let cx = &mut VisualTestContext::from_window(editor.into(), cx);
    let note = crate::note::Note::from_text("---\ncr: 3\nno closing fence\n".to_string());
    editor
        .update(cx, |editor, _window, cx| editor.set_note(note, cx))
        .unwrap();
    for _ in 0..2 {
        cx.update(|window, cx| window.draw(cx).clear(cx));
    }
    let rows = editor
        .read_with(cx, |editor, _cx| editor.frontmatter_rows())
        .unwrap();
    assert!(rows[0].1, "the rows opened as a block are still banded");
    assert!(rows[0].4, "and the band says which block it is");
}

/// Switching notes must not keep showing the note that was there before. The view
/// caches its style spans against the buffer's change id, and when that id counted
/// edits from zero, two notes nobody had edited shared one — so the short note was
/// painted with the long note's spans: markers that belong to nothing in it hid
/// bytes out of its words, and a span past its end indexed a row that does not
/// exist, which is the panic.
#[gpui::test]
fn switching_notes_recomputes_what_the_styles_say(cx: &mut TestAppContext) {
    cx.update(|cx| cx.bind_keys(keybindings()));
    let editor = cx.add_window(|_window, cx| MarkdownEditor::new(cx));
    let cx = &mut VisualTestContext::from_window(editor.into(), cx);

    // A long note whose fenced block sits far past the short note's last byte.
    let long = crate::note::Note::from_text(format!(
        "# Long\n\n{}\n```rust\nlet x = 1;\n```\n",
        "prose prose prose\n".repeat(40)
    ));
    editor
        .update(cx, |editor, _window, cx| {
            editor.set_note(std::rc::Rc::clone(&long), cx)
        })
        .unwrap();
    for _ in 0..2 {
        cx.update(|window, cx| window.draw(cx).clear(cx));
    }

    // Then the short note: fresh, unedited, and with fenced lines of its own.
    let short_text = "before\n\n```\nhidden\n```\n\nafter\n".to_string();
    let short = crate::note::Note::from_text(short_text.clone());
    editor
        .update(cx, |editor, _window, cx| {
            editor.set_note(std::rc::Rc::clone(&short), cx)
        })
        .unwrap();
    // Used to panic here: the long note's two fence spans both start past this
    // note's end, so the walk ran off the row table.
    for _ in 0..2 {
        cx.update(|window, cx| window.draw(cx).clear(cx));
    }

    let painted = editor
        .read_with(cx, |editor, _cx| editor.painted_lines())
        .unwrap();
    // What this note says should be painted: every row but its two fence rows.
    // `lines()` would drop the empty row the trailing newline leaves at the end of
    // the buffer, which is a row the frame paints like any other.
    let want: Vec<String> = short_text
        .split('\n')
        .filter(|line| !line.starts_with("```"))
        .map(|line| line.to_string())
        .collect();
    let got: Vec<String> = painted
        .iter()
        .map(|(start, end, _)| short_text[*start..*end].to_string())
        .collect();
    assert_eq!(
        got, want,
        "the short note is painted from its own text, with its own fences collapsed"
    );
}

/// A table is painted as a grid: one display line per row (never soft-wrapped,
/// however wide it is) and one painted piece per cell, so the buffer's display
/// model and the paint stay in step. The cursor is on the header row, which
/// brings the `---` delimiter row back as a line of its own.
#[gpui::test]
fn a_table_is_painted_cell_by_cell(cx: &mut TestAppContext) {
    cx.update(|cx| cx.bind_keys(keybindings()));

    let editor = cx.add_window(|_window, cx| MarkdownEditor::new(cx));
    let cx = &mut VisualTestContext::from_window(editor.into(), cx);
    let wide = "x".repeat(200);
    editor
        .update(cx, |editor, window, cx| {
            editor.set_text(
                format!("| a | {wide} |\n| --- | --- |\n| 1 | 2 |\nplain line\n"),
                cx,
            );
            let focus = editor.focus_handle(cx);
            window.focus(&focus, cx);
        })
        .unwrap();
    for _ in 0..2 {
        cx.update(|window, cx| window.draw(cx).clear(cx));
    }

    editor
        .update(cx, |editor, _window, _cx| {
            // The 200-character cell is far wider than the window, but a
            // table row is one grid row: wrapping it would put j/k out of
            // step with what is painted.
            assert_eq!(
                editor.display_line_count(),
                5,
                "the header, the rule row (the cursor is on the header, so it is drawn), the body row, the plain line and the trailing empty row"
            );
            assert_eq!(
                editor.painted_segments(),
                vec![2, 2, 2, 1, 1],
                "each table row paints one piece per column"
            );
        })
        .unwrap();
}

/// A table's `---` delimiter row is drawn as a line of its own while the cursor
/// is on the header above it (which is how its `:---:` markers get edited), and
/// collapses to nothing once the cursor moves into the body, where the table
/// reads as a grid again.
#[gpui::test]
fn a_table_delimiter_row_is_drawn_near_the_cursor(cx: &mut TestAppContext) {
    cx.update(|cx| cx.bind_keys(keybindings()));

    let editor = cx.add_window(|_window, cx| MarkdownEditor::new(cx));
    let cx = &mut VisualTestContext::from_window(editor.into(), cx);
    editor
        .update(cx, |editor, window, cx| {
            editor.set_text(
                "| Note | Links to |\n| :--- | ---: |\n| [[Welcome]] | **bold** |\n".to_string(),
                cx,
            );
            let focus = editor.focus_handle(cx);
            window.focus(&focus, cx);
        })
        .unwrap();
    for _ in 0..2 {
        cx.update(|window, cx| window.draw(cx).clear(cx));
    }

    // The cursor starts on the header row, so the rule row is drawn below it.
    let lines = editor
        .read_with(cx, |editor, _cx| editor.display_line_count())
        .unwrap();
    assert_eq!(
        lines, 4,
        "header, rule row, body row and the trailing empty row"
    );
    let pieces = editor
        .read_with(cx, |editor, _cx| editor.painted_pieces())
        .unwrap();
    assert_eq!(
        pieces[1],
        vec![":---", "---:"],
        "the rule row is painted as its own cells, alignment markers and all"
    );

    // shift-J is the cell-to-cell motion, so it steps over the rule row; the
    // cursor is now below it, and the row is gone.
    cx.simulate_keystrokes("J");
    let lines = editor
        .read_with(cx, |editor, _cx| editor.display_line_count())
        .unwrap();
    assert_eq!(
        lines, 3,
        "the rule row takes no space once the cursor leaves it"
    );
}

/// A fenced block's ``` lines are not drawn while the cursor is outside the
/// block, so the code reads as a block of text, and come back the moment the
/// cursor moves into it.
#[gpui::test]
fn a_fenced_block_collapses_its_fence_lines(cx: &mut TestAppContext) {
    cx.update(|cx| cx.bind_keys(keybindings()));

    let editor = cx.add_window(|_window, cx| MarkdownEditor::new(cx));
    let cx = &mut VisualTestContext::from_window(editor.into(), cx);
    editor
        .update(cx, |editor, window, cx| {
            editor.set_text("before\n```\nlet x = 1;\n```\nafter\n".to_string(), cx);
            let focus = editor.focus_handle(cx);
            window.focus(&focus, cx);
        })
        .unwrap();
    for _ in 0..2 {
        cx.update(|window, cx| window.draw(cx).clear(cx));
    }

    // The cursor is on `before`, outside the block: the two fence lines are
    // gone, and j steps straight from the prose into the code.
    let (lines, painted) = editor
        .read_with(cx, |editor, _cx| {
            (editor.display_line_count(), editor.painted_text())
        })
        .unwrap();
    assert_eq!(
        lines, 4,
        "before, the code line, after, and the trailing empty row"
    );
    assert_eq!(painted[1], "let x = 1;", "the code itself is untouched");

    cx.simulate_keystrokes("j");
    let (lines, painted) = editor
        .read_with(cx, |editor, _cx| {
            (editor.display_line_count(), editor.painted_text())
        })
        .unwrap();
    assert_eq!(
        lines, 6,
        "inside the block both fence lines are drawn again"
    );
    assert_eq!(painted[1], "```", "and stay editable");
}

/// A table cell is painted by the grid rather than as markdown, but a row the
/// cursor is not on still hides its markers: the user sees `Welcome`, not
/// `[[Welcome]]`. The delimiter row, drawn because the cursor is on the header,
/// keeps its alignment markers.
#[gpui::test]
fn a_table_cell_hides_its_markers(cx: &mut TestAppContext) {
    cx.update(|cx| cx.bind_keys(keybindings()));

    let editor = cx.add_window(|_window, cx| MarkdownEditor::new(cx));
    let cx = &mut VisualTestContext::from_window(editor.into(), cx);
    editor
        .update(cx, |editor, window, cx| {
            editor.set_text(
                "| Note | Links to |\n| ---- | ---- |\n| [[Welcome]] | **bold** |\n".to_string(),
                cx,
            );
            let focus = editor.focus_handle(cx);
            window.focus(&focus, cx);
        })
        .unwrap();
    for _ in 0..2 {
        cx.update(|window, cx| window.draw(cx).clear(cx));
    }

    editor
        .update(cx, |editor, _window, _cx| {
            let pieces = editor.painted_pieces();
            assert_eq!(
                pieces[0],
                vec!["Note", "Links to"],
                "the cursor's own row keeps its syntax"
            );
            assert_eq!(
                pieces[1],
                vec!["----", "----"],
                "the rule row is drawn as its own text while the cursor is on the header"
            );
            assert_eq!(
                pieces[2],
                vec!["Welcome", "bold"],
                "the grid hides the pipes and live preview hides the markers"
            );
        })
        .unwrap();
}

/// Live preview: a row the cursor is not on is painted without its markdown
/// markers, the cursor's row keeps them, and the buffer never changes.
#[gpui::test]
fn live_preview_hides_markers_off_the_cursor_row(cx: &mut TestAppContext) {
    cx.update(|cx| cx.bind_keys(keybindings()));

    let editor = cx.add_window(|_window, cx| MarkdownEditor::new(cx));
    let cx = &mut VisualTestContext::from_window(editor.into(), cx);
    editor
        .update(cx, |editor, window, cx| {
            editor.set_text("# Heading\n\nSome **bold** and [[Note]].\n".to_string(), cx);
            let focus = editor.focus_handle(cx);
            window.focus(&focus, cx);
        })
        .unwrap();
    for _ in 0..2 {
        cx.update(|window, cx| window.draw(cx).clear(cx));
    }

    // The cursor sits at the start of row 0, so that row still shows its
    // syntax and the rows around it read as their reader will see them.
    let painted = editor
        .read_with(cx, |editor, _cx| editor.painted_text())
        .unwrap();
    assert_eq!(
        painted[0], "# Heading",
        "the cursor's own row keeps its markers"
    );
    assert_eq!(
        painted[2], "Some bold and Note.",
        "an inactive row is painted without its markers"
    );

    // Moving the cursor flips which row shows its syntax.
    cx.simulate_keystrokes("j j");
    let (painted, text) = editor
        .read_with(cx, |editor, _cx| (editor.painted_text(), editor.text()))
        .unwrap();
    assert_eq!(
        painted[0], "Heading",
        "the row the cursor left has its markers hidden now"
    );
    assert_eq!(
        painted[2], "Some **bold** and [[Note]].",
        "the row the cursor is on shows its markers"
    );
    assert_eq!(
        text, "# Heading\n\nSome **bold** and [[Note]].\n",
        "hiding markers is a paint decision: the note keeps every byte"
    );
}

/// A thematic break is drawn as a rule across the editor rather than as the
/// dashes the file holds, and the dashes come back on the row the cursor is on.
#[gpui::test]
fn a_thematic_break_is_painted_as_a_rule(cx: &mut TestAppContext) {
    cx.update(|cx| cx.bind_keys(keybindings()));

    let editor = cx.add_window(|_window, cx| MarkdownEditor::new(cx));
    let cx = &mut VisualTestContext::from_window(editor.into(), cx);
    editor
        .update(cx, |editor, window, cx| {
            editor.set_text("above\n\n---\n\nbelow\n".to_string(), cx);
            let focus = editor.focus_handle(cx);
            window.focus(&focus, cx);
        })
        .unwrap();
    for _ in 0..2 {
        cx.update(|window, cx| window.draw(cx).clear(cx));
    }

    let (painted, rules) = editor
        .read_with(cx, |editor, _cx| {
            (editor.painted_text(), editor.painted_rules())
        })
        .unwrap();
    assert_eq!(painted[2], "", "the dashes themselves are not painted");
    assert_eq!(rules, vec![2], "the row is painted as a rule instead");

    // The cursor's own row shows its syntax again, so it can be edited.
    cx.simulate_keystrokes("j j");
    let (painted, rules) = editor
        .read_with(cx, |editor, _cx| {
            (editor.painted_text(), editor.painted_rules())
        })
        .unwrap();
    assert_eq!(painted[2], "---", "the cursor's row shows its dashes");
    assert!(rules.is_empty(), "no rule while the dashes are visible");
}

/// A properties block is not a divider. Its fences keep the dashes the author wrote
/// and wear the block's colour, and only a real thematic break becomes a rule across
/// the editor — which is how a reader tells properties that are being indexed from a
/// line someone drew, and from a block that silently indexes nothing.
#[gpui::test]
fn a_properties_block_is_not_painted_as_a_rule(cx: &mut TestAppContext) {
    cx.update(|cx| cx.bind_keys(keybindings()));

    let editor = cx.add_window(|_window, cx| MarkdownEditor::new(cx));
    let cx = &mut VisualTestContext::from_window(editor.into(), cx);
    editor
        .update(cx, |editor, window, cx| {
            editor.set_text("---\ncr: 3\n---\n\nA rule:\n\n---\n".to_string(), cx);
            let focus = editor.focus_handle(cx);
            window.focus(&focus, cx);
        })
        .unwrap();
    // The caret starts on row 0, and the caret's row always shows its syntax; move it
    // off the block so the paint decision is the one under test.
    cx.simulate_keystrokes("j j j");
    for _ in 0..2 {
        cx.update(|window, cx| window.draw(cx).clear(cx));
    }

    let (painted, rules) = editor
        .read_with(cx, |editor, _cx| {
            (editor.painted_text(), editor.painted_rules())
        })
        .unwrap();
    assert_eq!(painted[0], "---", "the block's fence keeps its dashes");
    assert_eq!(painted[2], "---", "and so does its closing fence");
    assert_eq!(rules, vec![6], "only the real thematic break is a rule");
}

/// The case the colour exists for: an opening fence with no closing one. The parser
/// sees no block, so the note has no properties at all, and the line used to draw as
/// a decorative rule.
#[gpui::test]
fn an_unclosed_properties_block_is_not_painted_as_a_rule(cx: &mut TestAppContext) {
    cx.update(|cx| cx.bind_keys(keybindings()));

    let editor = cx.add_window(|_window, cx| MarkdownEditor::new(cx));
    let cx = &mut VisualTestContext::from_window(editor.into(), cx);
    editor
        .update(cx, |editor, window, cx| {
            editor.set_text("---\ncr: 3\n\n# Goblin\n".to_string(), cx);
            let focus = editor.focus_handle(cx);
            window.focus(&focus, cx);
        })
        .unwrap();
    cx.simulate_keystrokes("j j j");
    for _ in 0..2 {
        cx.update(|window, cx| window.draw(cx).clear(cx));
    }

    let (painted, rules) = editor
        .read_with(cx, |editor, _cx| {
            (editor.painted_text(), editor.painted_rules())
        })
        .unwrap();
    assert_eq!(
        painted[0], "---",
        "the fence that failed is visible, not a rule"
    );
    assert!(rules.is_empty(), "nothing here is a thematic break");
}

/// A callout is painted as a box that covers every row of the block, with its
/// `>` markers and `[!type]` header hidden on the rows the cursor is not on.
#[gpui::test]
fn a_callout_is_painted_as_a_box(cx: &mut TestAppContext) {
    cx.update(|cx| cx.bind_keys(keybindings()));

    let editor = cx.add_window(|_window, cx| MarkdownEditor::new(cx));
    let cx = &mut VisualTestContext::from_window(editor.into(), cx);
    editor
        .update(cx, |editor, window, cx| {
            editor.set_text(
                "> [!warning] Watch out\n> mind the gap\n\nplain\n".to_string(),
                cx,
            );
            let focus = editor.focus_handle(cx);
            window.focus(&focus, cx);
        })
        .unwrap();
    for _ in 0..2 {
        cx.update(|window, cx| window.draw(cx).clear(cx));
    }

    // The cursor starts on the title row, whose syntax stays visible so it can
    // be edited, while the body row is already painted as its reader sees it.
    let (painted, boxes, marks) = editor
        .read_with(cx, |editor, _cx| {
            (
                editor.painted_text(),
                editor.painted_callouts(),
                editor.painted_callout_marks(),
            )
        })
        .unwrap();
    assert_eq!(painted[0], "> [!warning] Watch out");
    assert_eq!(painted[1], " mind the gap");
    assert_eq!(
        boxes,
        vec![0, 1],
        "both rows of the block get the box, and no row outside it"
    );
    assert_eq!(
        marks,
        vec![0],
        "the box gets one kind mark, on its header row — not one per row"
    );

    // With the cursor below the block, the header's brackets are hidden but the
    // type name is kept: it is the box's title.
    cx.simulate_keystrokes("j j");
    let (painted, boxes, marks) = editor
        .read_with(cx, |editor, _cx| {
            (
                editor.painted_text(),
                editor.painted_callouts(),
                editor.painted_callout_marks(),
            )
        })
        .unwrap();
    assert_eq!(
        painted[0], " warning Watch out",
        "the quote markers and the header's brackets are hidden"
    );
    assert_eq!(boxes, vec![0, 1]);
    assert_eq!(
        marks,
        vec![0],
        "the mark stays on the box's header row with the cursor elsewhere, and the body \
         row still gets no mark"
    );
}

/// Every kind's mark is drawn, and none of them fails to build.
///
/// The shapes are hand-built polygons, and a malformed one draws *nothing at all* rather
/// than erroring — gpui has no fallback for a path lyon could not tessellate. So the
/// failure mode of a typo in `line::marks` is a callout that quietly loses its glyph,
/// which no amount of looking at a screenshot of one callout would catch. This paints a
/// box of every kind, including one Obsidian does not know, and the `debug_assert` in
/// [`crate::line::marks`] turns an unbuilt path into a test failure.
#[gpui::test]
fn every_callout_kind_draws_a_mark(cx: &mut TestAppContext) {
    let editor = cx.add_window(|_window, cx| MarkdownEditor::new(cx));
    let cx = &mut VisualTestContext::from_window(editor.into(), cx);
    let kinds = [
        "note",
        "abstract",
        "info",
        "todo",
        "tip",
        "success",
        "question",
        "warning",
        "failure",
        "danger",
        "bug",
        "example",
        "quote",
        "a type nobody knows",
    ];
    let text = kinds
        .iter()
        .map(|kind| format!("> [!{kind}]\n> body\n\n"))
        .collect::<String>();
    editor
        .update(cx, |editor, window, cx| {
            editor.set_text(text, cx);
            let focus = editor.focus_handle(cx);
            window.focus(&focus, cx);
        })
        .unwrap();
    for _ in 0..2 {
        cx.update(|window, cx| window.draw(cx).clear(cx));
    }

    let (boxes, marks) = editor
        .read_with(cx, |editor, _cx| {
            (editor.painted_callouts(), editor.painted_callout_marks())
        })
        .unwrap();
    // How many boxes are on screen at all depends on the test window's height, so the
    // expectation is read off what was painted rather than fixed at fourteen: a box starts
    // where the callout rows stop being consecutive, and each one gets exactly one mark.
    let expected: Vec<usize> = boxes
        .iter()
        .enumerate()
        .filter(|(i, row)| *i == 0 || **row - 1 != boxes[*i - 1])
        .map(|(_, row)| *row)
        .collect();
    assert!(!boxes.is_empty(), "some callout boxes are painted");
    assert_eq!(marks, expected, "one mark per box, on the box's header row");
}

/// A click on a row whose markers are hidden has to land on the visible
/// character rather than on syntax that is not drawn, and the cursor and
/// selection quads have to be drawn where the text actually is.
#[gpui::test]
fn a_click_lands_on_visible_text(cx: &mut TestAppContext) {
    cx.update(|cx| cx.bind_keys(keybindings()));

    let editor = cx.add_window(|_window, cx| MarkdownEditor::new(cx));
    let cx = &mut VisualTestContext::from_window(editor.into(), cx);
    editor
        .update(cx, |editor, window, cx| {
            editor.set_text("first line\n\na **b** c\n".to_string(), cx);
            let focus = editor.focus_handle(cx);
            window.focus(&focus, cx);
        })
        .unwrap();
    for _ in 0..2 {
        cx.update(|window, cx| window.draw(cx).clear(cx));
    }

    // Row 2 is `a **b** c` painted as `a b c`: the `b` is at buffer offset 16
    // and the hidden `**` before it at 14.
    editor
        .update(cx, |editor, _window, _cx| {
            assert_eq!(editor.painted_text()[2], "a b c");
            let at_marker = editor.x_for_offset(2, 14).unwrap();
            assert_eq!(
                editor.offset_at_x(2, at_marker),
                Some(16),
                "clicking the gap where the hidden markers were lands on the `b`"
            );
            // A visible character round-trips exactly.
            let at_b = editor.x_for_offset(2, 16).unwrap();
            assert_eq!(editor.offset_at_x(2, at_b), Some(16));
            // The hidden markers occupy no room: both ends of the gap are the
            // same x, which is where the `b` is drawn.
            assert_eq!(at_marker, editor.x_for_offset(2, 15).unwrap());
        })
        .unwrap();
}

/// A folded heading carries a marker saying how many rows it hides, and clicking
/// either half of it — the glyph in the gutter or the count after the text — opens
/// the section again instead of moving the cursor.
#[gpui::test]
fn a_folded_heading_is_marked_and_clickable(cx: &mut TestAppContext) {
    cx.update(|cx| cx.bind_keys(keybindings()));

    let editor = cx.add_window(|_window, cx| MarkdownEditor::new(cx));
    let cx = &mut VisualTestContext::from_window(editor.into(), cx);
    editor
        .update(cx, |editor, window, cx| {
            editor.set_text("# Top\none\ntwo\n# Other".to_string(), cx);
            let focus = editor.focus_handle(cx);
            window.focus(&focus, cx);
        })
        .unwrap();
    for _ in 0..2 {
        cx.update(|window, cx| window.draw(cx).clear(cx));
    }

    cx.simulate_keystrokes("z a");
    let (markers, painted) = editor
        .read_with(cx, |editor, _cx| {
            (editor.painted_fold_markers(), editor.painted_text())
        })
        .unwrap();
    assert_eq!(
        markers,
        vec![(0, " 2 more lines".to_string())],
        "the heading row carries the count"
    );
    // The marker is not buffer text, so it is painted beside the row rather than
    // spliced into it: the painted line is still exactly the row.
    assert_eq!(painted[0], "# Top");

    // Entry 1 is the count after the row's text; the gutter's glyph is tested on its
    // own in `a_fold_is_clickable_in_the_gutter`.
    let (index, x0, x1) = editor
        .read_with(cx, |editor, _cx| editor.fold_marker_bounds())
        .unwrap()
        .remove(1);
    assert_eq!(index, 0);
    assert!(x1 > x0, "the marker is wide enough to click");
    let (top, bottom) = editor
        .read_with(cx, |editor, _cx| editor.hit_line_edges(0))
        .unwrap()
        .unwrap();

    cx.simulate_click(
        gpui::point((x0 + x1) / 2., (top + bottom) / 2.),
        gpui::Modifiers::none(),
    );
    let lines = editor
        .read_with(cx, |editor, _cx| editor.display_line_count())
        .unwrap();
    assert_eq!(lines, 4, "clicking the marker opened the section");
}

/// A fold has two click targets, and the gutter's really is in the gutter.
///
/// The gutter is a 16 px column and the clip that makes it paintable at all ends at
/// its left edge, so a mark wider than the column is cropped in silence. Holding the
/// glyph inside the column is what lets the next gutter feature inherit the same
/// placement without checking it again.
#[gpui::test]
fn a_fold_is_clickable_in_the_gutter(cx: &mut TestAppContext) {
    cx.update(|cx| cx.bind_keys(keybindings()));

    let editor = cx.add_window(|_window, cx| MarkdownEditor::new(cx));
    let cx = &mut VisualTestContext::from_window(editor.into(), cx);
    editor
        .update(cx, |editor, window, cx| {
            editor.set_text("# Top\none\ntwo\n# Other".to_string(), cx);
            let focus = editor.focus_handle(cx);
            window.focus(&focus, cx);
        })
        .unwrap();
    for _ in 0..2 {
        cx.update(|window, cx| window.draw(cx).clear(cx));
    }

    cx.simulate_keystrokes("z a");
    let (targets, text_left) = editor
        .read_with(cx, |editor, _cx| {
            (
                editor.fold_marker_bounds(),
                editor.hit_line_x(0).map(|(left, _)| left),
            )
        })
        .unwrap();
    let text_left = text_left.unwrap();
    assert_eq!(
        targets.len(),
        2,
        "a fold is clickable in the gutter and after the row's text"
    );
    let (_, gutter_x0, gutter_x1) = targets[0];
    let (_, label_x0, label_x1) = targets[1];
    assert!(
        gutter_x0 >= text_left - crate::style::GUTTER,
        "the fold glyph spans {:?}..{:?}, past the {} px gutter that ends at {:?}",
        f32::from(gutter_x0),
        f32::from(gutter_x1),
        f32::from(crate::style::GUTTER),
        f32::from(text_left - crate::style::GUTTER),
    );
    assert!(
        gutter_x1 <= text_left,
        "the fold glyph sits in the gutter, not over the text"
    );
    assert!(
        label_x0 > text_left && label_x1 > label_x0,
        "the count follows the row's text"
    );

    let (top, bottom) = editor
        .read_with(cx, |editor, _cx| editor.hit_line_edges(0))
        .unwrap()
        .unwrap();
    // A click left of the line's content edge still resolves to that line, because the
    // hit lines are selected by y: the gutter is part of the editor, not a gap.
    cx.simulate_click(
        gpui::point((gutter_x0 + gutter_x1) / 2., (top + bottom) / 2.),
        gpui::Modifiers::none(),
    );
    let lines = editor
        .read_with(cx, |editor, _cx| editor.display_line_count())
        .unwrap();
    assert_eq!(lines, 4, "clicking the gutter glyph opened the section");
}

/// The disclosure has to fit the column it is drawn in, at the largest row it appears on.
///
/// gpui crops anything wider than the gutter **in silence** — no panic, no warning, just
/// a chevron with its point bitten off, which is an affordance that stopped working
/// without saying so. So the size of the shaped glyph is pinned here against the column,
/// at a level-one heading (22 px), where the temptation to scale the mark with the row is
/// strongest.
#[gpui::test]
fn the_disclosure_glyph_fits_the_gutter_at_the_largest_heading(cx: &mut TestAppContext) {
    cx.update(|cx| cx.bind_keys(keybindings()));

    let editor = cx.add_window(|_window, cx| MarkdownEditor::new(cx));
    let cx = &mut VisualTestContext::from_window(editor.into(), cx);
    editor
        .update(cx, |editor, window, cx| {
            editor.set_text("# Top\none\ntwo\n# Other".to_string(), cx);
            let focus = editor.focus_handle(cx);
            window.focus(&focus, cx);
        })
        .unwrap();
    for _ in 0..2 {
        cx.update(|window, cx| window.draw(cx).clear(cx));
    }
    cx.simulate_keystrokes("z a");

    let (index, x0, x1) = editor
        .read_with(cx, |editor, _cx| editor.fold_marker_bounds())
        .unwrap()
        .remove(0);
    assert_eq!(index, 0, "the folded heading is the first line");
    let width = (x1 - x0).as_f32();
    let air = crate::style::GUTTER.as_f32() - crate::style::MARK_GUT.as_f32() - width;
    assert!(
        width > 9.5,
        "the chevron is big enough to see next to a heading: {width} px wide"
    );
    assert!(
        air >= 1.0,
        "…and still fits the 16 px column with air at its left edge: {width} px wide, \
         {air} px of air left"
    );
}

/// Live markdown styling must not disturb the wrap model. Rows painted with
/// a wide face (headings, strong, quotes) have to be *measured* with that
/// face too, or a painted segment can overflow the wrap width and the break
/// points stop matching what the user sees.
#[gpui::test]
fn styled_markdown_keeps_the_wrap_accurate(cx: &mut TestAppContext) {
    cx.update(|cx| cx.bind_keys(keybindings()));

    let editor = cx.add_window(|_window, cx| MarkdownEditor::new(cx));
    let cx = &mut VisualTestContext::from_window(editor.into(), cx);
    let mut note = String::new();
    for _ in 0..4 {
        note.push_str("# A heading with **bold** in it, long enough to wrap\n");
        note.push_str("> a quoted line **with bold** in it, long enough to wrap too\n");
        note.push_str("- an item with `inline code` and [[Another Note]] and **strong**\n");
    }
    editor
        .update(cx, |editor, window, cx| {
            editor.set_text(note, cx);
            let focus = editor.focus_handle(cx);
            window.focus(&focus, cx);
        })
        .unwrap();
    for _ in 0..2 {
        cx.update(|window, cx| window.draw(cx).clear(cx));
    }

    let (ranges, width) = editor
        .read_with(cx, |editor, _cx| {
            (editor.display_ranges(), editor.wrap_width())
        })
        .unwrap();
    let painted = editor
        .read_with(cx, |editor, _cx| editor.painted_lines())
        .unwrap();
    assert!(
        ranges.len() >= 12,
        "the styled note should wrap into many display lines, got {}",
        ranges.len()
    );
    assert_eq!(ranges.len(), painted.len(), "model and paint agree");
    for (model, paint) in ranges.iter().zip(&painted) {
        assert_eq!(
            (model.0, model.1),
            (paint.0, paint.1),
            "the buffer's display lines must be exactly the painted ones"
        );
    }
    for (i, (_, _, w)) in painted.iter().enumerate() {
        assert!(
            *w <= width,
            "styled display line {i} is {w:?} wide, over the {width:?} wrap width"
        );
    }
}

/// Headings are painted at a larger size, and their rows have to be
/// *wrapped* at that size too, or a long heading's break points would not
/// match what is on screen.
#[gpui::test]
fn headings_are_painted_larger(cx: &mut TestAppContext) {
    cx.update(|cx| cx.bind_keys(keybindings()));

    let editor = cx.add_window(|_window, cx| MarkdownEditor::new(cx));
    let cx = &mut VisualTestContext::from_window(editor.into(), cx);
    editor
        .update(cx, |editor, window, cx| {
            editor.set_text("# Heading text here\nBody text here xx\n".to_string(), cx);
            let focus = editor.focus_handle(cx);
            window.focus(&focus, cx);
        })
        .unwrap();
    for _ in 0..2 {
        cx.update(|window, cx| window.draw(cx).clear(cx));
    }

    let painted = editor
        .read_with(cx, |editor, _cx| editor.painted_lines())
        .unwrap();
    let heights = editor
        .read_with(cx, |editor, _cx| editor.painted_heights())
        .unwrap();
    assert_eq!(
        painted.len(),
        3,
        "three display lines (the trailing newline leaves an empty row)"
    );
    assert!(
        painted[0].2 > painted[1].2,
        "the heading line ({:?}) should be painted wider than the body line ({:?})",
        painted[0].2,
        painted[1].2
    );
    assert!(
        heights[0] > heights[1],
        "the heading row ({:?}) should be taller than the body row ({:?})",
        heights[0],
        heights[1]
    );
}

/// Styling must not disturb editing: the same vim keys work on a styled
/// note, and the style cache has to follow every edit.
#[gpui::test]
fn editing_a_styled_note(cx: &mut TestAppContext) {
    cx.update(|cx| cx.bind_keys(keybindings()));

    let editor = cx.add_window(|_window, cx| MarkdownEditor::new(cx));
    let cx = &mut VisualTestContext::from_window(editor.into(), cx);
    editor
        .update(cx, |editor, window, cx| {
            editor.set_text("## Title **bold**\n- [ ] task `code`\n".to_string(), cx);
            let focus = editor.focus_handle(cx);
            window.focus(&focus, cx);
        })
        .unwrap();
    for _ in 0..2 {
        cx.update(|window, cx| window.draw(cx).clear(cx));
    }

    cx.simulate_keystrokes("j d d");
    let text = editor.read_with(cx, |editor, _cx| editor.text()).unwrap();
    assert_eq!(
        text, "## Title **bold**\n",
        "`dd` should delete the task line"
    );

    // `k` first: after deleting the last line the cursor sits on the empty
    // row the trailing newline leaves behind (vim steps up to the previous
    // line instead; noted as a cursor-model nit in PROJECT.md).
    cx.simulate_keystrokes("k 0 i x");
    let text = editor.read_with(cx, |editor, _cx| editor.text()).unwrap();
    assert_eq!(text, "x## Title **bold**\n", "`i` should still insert");

    // Painting the edited note must not panic even though the style cache
    // was rebuilt after the change.
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let painted = editor
        .read_with(cx, |editor, _cx| editor.painted_lines())
        .unwrap();
    assert_eq!(painted.len(), 2, "two display lines after the edit");
}

/// The note is not flush against the window's chrome, and a picker floats *over*
/// it: opening one used to shrink the text area, which re-wrapped and shifted
/// every line on screen.
#[gpui::test]
fn the_note_has_margins_and_the_picker_floats_over_it(cx: &mut TestAppContext) {
    let (_dir, window) = workspace(cx, &["Welcome.md"]);
    let cx = &mut VisualTestContext::from_window(window.into(), cx);
    cx.simulate_keystrokes("i");
    cx.simulate_input("hello");
    cx.simulate_keystrokes("escape");

    let origin = |window: &WindowHandle<Workspace>, cx: &mut VisualTestContext| {
        window
            .update(cx, |ws, _window, cx| ws.note_origin(cx))
            .unwrap()
    };
    let before = origin(&window, cx);
    let (top, left) = before.expect("the note is painted");
    // The sidebar is 260px wide, so anything at its edge would report 260; the
    // note's padding has to put the text clearly to the right of that.
    assert!(
        left > px(260.) + px(8.),
        "the text is inset from the sidebar, got {left:?}"
    );
    assert!(top > px(8.), "the text is inset from the top, got {top:?}");

    cx.simulate_keystrokes("space f");
    assert_eq!(
        origin(&window, cx),
        before,
        "an open picker must not move a single line of the note"
    );
}
