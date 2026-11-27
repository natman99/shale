//! A searchable list: quick-open of notes and the command palette today, and the
//! widget vault search reuses.
//!
//! The same shape as the prompt — a [`Field`] on top, keys handled through the
//! same actions — plus the two things a prompt does not need: the rows are
//! re-ranked with [`shale_core::fuzzy`] on every keystroke, and one row is
//! highlighted so `enter` or the arrow keys can choose it without the mouse.
//!
//! Every other printable key belongs to the field. That is why the motions are
//! the arrows and not `j`/`k`: a picker is a text field first, and a user typing
//! `json` into quick-open means the note called json.
//!
//! A picker is generic over what a row stands for (`PickerTarget` in the
//! workspace), and the payload travels *inside* the row list rather than in a
//! parallel array the caller has to keep in step: a picker whose rows are
//! re-derived from the query changes their number and their order on every
//! keystroke, which is exactly when a parallel array goes wrong.
//!
//! The list is a *window* over the ranked rows rather than a scrolling element:
//! the window slides to keep the selection inside it, which is all a keyboard
//! user needs and needs no scroll state of its own. [`crate::list`] holds that
//! arithmetic, shared with the popup panel.

use std::ops::Range;
use std::rc::Rc;

use gpui::{
    App, Bounds, Context, CursorStyle, EntityInputHandler, EventEmitter, FocusHandle, Focusable,
    Font, InteractiveElement, IntoElement, ParentElement, Pixels, Point, Render, SharedString,
    Styled, StyledText, TextRun, UTF16Selection, Window, div, font, prelude::*, px, rgb,
};
use shale_core::theme::Palette;

use crate::acts::{
    FieldBackspace, FieldCancel, FieldDelete, FieldDeleteWordBack, FieldLeft, FieldRight,
    FieldSubmit, PickerDown, PickerUp,
};
use crate::field::{Field, FieldElement, FieldOwner, approx_char_width};
use crate::field_key_actions;
use crate::style::CHIP_RADIUS;

/// The key context the picker's bindings live in. Like the prompt it is drawn as
/// a *sibling* of the tree and the editor, because gpui enables a context's
/// bindings whenever that context is in the focused element's stack: nested
/// inside either one, their `j`/`k` would swallow the letters being typed — which
/// is also why the picker's own bindings leave every printable key to the field.
pub(crate) const CONTEXT: &str = "picker";

/// How many rows are visible at once.
///
/// Fixed rather than worked out from the window's height, which is what keeps the
/// panel's height predictable; a window much shorter than this clips the bottom
/// rows, and the selection scrolls out of the clip rather than off the panel.
const VISIBLE_ROWS: usize = 12;

/// How many ranked rows to keep. A vault with more notes than this is only
/// searched for the best matches, which is also what keeps a keystroke cheap.
///
/// The scan is every note either way — `ranked` has to look at all of them to know
/// which are best — so this only bounds the list the picker holds and draws a
/// window over. It used to be 200, which a few thousand notes quietly outran: the
/// note the user was looking for was ranked and then thrown away.
const RANK_LIMIT: usize = 1000;

/// What the user did with the picker.
#[derive(Clone)]
pub(crate) enum PickerEvent {
    /// Enter on the highlighted row. Nothing more is needed: the row carries
    /// what it stands for.
    Choose,
    /// The highlighted row moved — by `j`/`k`, by typing, or by the pointer
    /// resting on a row. The window decides what a row being pointed at means;
    /// the theme picker previews it, and nothing else answers.
    Highlight,
    /// Escape: nothing was chosen.
    Cancel,
}

/// Rows that cannot be listed up front, given the query: vault search has to read
/// every note, so its rows only exist once something has been typed. The rows are
/// shown in the order the source returns them — a search already decided what is
/// worth showing, and re-ranking it as a subsequence would only muddy that.
pub(crate) type RowSource<T> = Rc<dyn Fn(&str) -> Vec<(PickerItem, T)>>;

/// One row the picker can offer.
#[derive(Clone)]
pub(crate) struct PickerItem {
    /// The text the row leads with: a note's name, a command's name.
    pub label: SharedString,
    /// Dimmer text after it: the folder a note lives in, the key a command is
    /// bound to, the line a search hit is on.
    pub detail: SharedString,
    /// Which bytes of [`detail`](Self::detail) to bring forward. A row that answers
    /// an operator carries the note's own text here — the line that makes
    /// `tag:monster` true — and the part the query named is drawn in
    /// [`Palette::match_text`] the way a matched label is.
    ///
    /// The *source* supplies these rather than the ranker, because the ranker only
    /// knows the query string, and for `tag:character` the string `tag:character`
    /// is not in the evidence: the value `character` is.
    pub detail_ranges: Vec<(usize, usize)>,
    /// What the query is matched against, which is usually wider than the label:
    /// a note's whole path, so `no/an` reaches `notes/Another Note.md`.
    pub search: SharedString,
}

/// A row exactly as it is drawn: its label, its detail, and the detail's painted
/// runs as `(length, brought forward)`. What the test accessor hands back, and the
/// shape a search answer is checked against.
#[cfg(test)]
pub(crate) type ShownRow = (String, String, Vec<(usize, bool)>);

/// One row in ranked order.
struct Row {
    /// Which item of the picker's current list this row is.
    item: usize,
    /// Which characters of the *label* the query matched. The query is ranked
    /// against the wider search text, so these are computed separately: a query
    /// that only matched the folder part of a path highlights nothing in the
    /// name, which is honest about why the row is there.
    label_ranges: Vec<(usize, usize)>,
}

/// A searchable list with one row highlighted.
pub(crate) struct Picker<T: Clone + 'static> {
    focus_handle: FocusHandle,
    /// The question shown above the field.
    label: SharedString,
    /// What has been typed so far, and where the caret is.
    field: Field,
    /// Everything that could be chosen: the row's text and what it stands for.
    /// For a sourced picker this is rebuilt from the query on every keystroke.
    items: Vec<(PickerItem, T)>,
    /// `Some` when the rows come from the query rather than from a list the
    /// caller passed in.
    source: Option<RowSource<T>>,
    /// `(row, index into items)`, best first, recomputed whenever the query
    /// changes. With an empty query this is every item in the caller's order.
    ranked: Vec<Row>,
    /// Which entry of `ranked` is highlighted.
    selected: usize,
    /// The colours the picker is drawn with, taken from the workspace when it
    /// opens.
    palette: Rc<Palette>,
    /// The editor's resolved font family, so the rows match the note text.
    family: SharedString,
    /// Text size in points.
    size: f32,
}

impl<T: Clone + 'static> Picker<T> {
    /// A picker over a list that already exists — every note, every command.
    pub(crate) fn new(
        label: impl Into<SharedString>,
        items: Vec<(PickerItem, T)>,
        palette: Rc<Palette>,
        family: SharedString,
        size: f32,
        cx: &mut App,
    ) -> Self {
        let mut picker = Self {
            focus_handle: cx.focus_handle(),
            label: label.into(),
            field: Field::new(""),
            items,
            source: None,
            ranked: Vec::new(),
            selected: 0,
            palette,
            family,
            size,
        };
        picker.rerank();
        picker
    }

    /// A picker whose rows are built from the query, for a list too expensive to
    /// produce before anything has been typed. `seed` is what the field starts
    /// holding — empty for a search the user types from scratch, and `prop:key` when
    /// the properties pane hands a key over so the reader can widen the question
    /// instead of retyping it.
    pub(crate) fn sourced(
        label: impl Into<SharedString>,
        source: RowSource<T>,
        seed: &str,
        palette: Rc<Palette>,
        family: SharedString,
        size: f32,
        cx: &mut App,
    ) -> Self {
        let mut picker = Self {
            focus_handle: cx.focus_handle(),
            label: label.into(),
            field: Field::new(seed),
            items: Vec::new(),
            source: Some(source),
            ranked: Vec::new(),
            selected: 0,
            palette,
            family,
            size,
        };
        picker.rerank();
        picker
    }

    /// What `enter` would choose, or `None` when there is nothing to choose.
    pub(crate) fn chosen(&self) -> Option<T> {
        self.ranked
            .get(self.selected)
            .map(|row| self.items[row.item].1.clone())
    }

    /// How many rows matched.
    pub(crate) fn matches(&self) -> usize {
        self.ranked.len()
    }

    /// The row the pointer is over becomes the highlighted one, so the pointer
    /// and the keyboard always agree about what `enter` would choose.
    pub(crate) fn hover_row(&mut self, row: usize, cx: &mut Context<Self>) {
        if row >= self.ranked.len() || row == self.selected {
            return;
        }
        self.selected = row;
        cx.notify();
        cx.emit(PickerEvent::Highlight);
    }

    /// Repaint the panel with `palette`. The theme picker previews the theme its
    /// rows name, and the panel is drawn in the theme it is offering, so the
    /// preview is not hidden by the panel that shows it.
    pub(crate) fn set_palette(&mut self, palette: Rc<Palette>, cx: &mut Context<Self>) {
        self.palette = palette;
        cx.notify();
    }

    /// Re-rank the rows for the current query and put the selection back on the
    /// best one: typing narrows the list, so the row the user wants is the one
    /// that just moved to the top.
    /// What the field holds. A test reads the query itself rather than inferring it
    /// from the rows, because two different queries can answer with the same rows.
    #[cfg(test)]
    pub(crate) fn field_text(&self) -> &str {
        self.field.text()
    }

    /// A paste or a cut changed the query, so the rows are re-searched and the
    /// highlight re-emitted — the same follow-up a typed character gets.
    fn field_text_changed(&mut self, cx: &mut Context<Self>) {
        self.rerank();
        cx.emit(PickerEvent::Highlight);
    }

    fn rerank(&mut self) {
        let query = self.field.text().to_string();
        if let Some(source) = self.source.clone() {
            // The source did the finding; its order is the order to show.
            self.items = source(&query);
            self.ranked = self
                .items
                .iter()
                .enumerate()
                .map(|(idx, (item, _))| Row {
                    item: idx,
                    // A search hit is there because the query is *in* the line,
                    // so the highlight is that substring, not a fuzzy alignment.
                    label_ranges: substring_ranges(item.label.as_str(), &query),
                })
                .collect();
            self.selected = 0;
            return;
        }
        let ranked = if query.is_empty() {
            self.items
                .iter()
                .enumerate()
                .map(|(idx, _)| Row {
                    item: idx,
                    label_ranges: Vec::new(),
                })
                .collect()
        } else {
            shale_core::ranked(&query, &self.items, RANK_LIMIT, |(item, _)| {
                item.search.as_str()
            })
            .into_iter()
            // The score is what put the row here; the list is already in order.
            .map(|(_, idx)| Row {
                item: idx,
                label_ranges: shale_core::fuzzy_match(&query, self.items[idx].0.label.as_str())
                    .map(|in_label| in_label.ranges)
                    .unwrap_or_default(),
            })
            .collect()
        };
        self.ranked = ranked;
        self.selected = 0;
    }

    /// Every row on offer, in the order the picker shows them, as their payloads.
    ///
    /// A test that asks *which* rows rather than how many needs this: two sets of
    /// the same size pass a count and disagree on what they named. Test-only, so the
    /// widget does not carry an accessor nothing in the app calls.
    #[cfg(test)]
    pub(crate) fn offered(&self) -> impl Iterator<Item = &T> {
        self.ranked.iter().map(|row| &self.items[row.item].1)
    }

    /// Every row as it is drawn: its label, its detail, and the detail's painted
    /// runs as `(length, brought forward)`. A test that asks *what a row shows* —
    /// rather than which note it stands for — needs this, because the evidence a
    /// search answer carries lives in the item and nowhere else. The runs come from
    /// the same call the row paints from.
    #[cfg(test)]
    pub(crate) fn shown(&self) -> Vec<ShownRow> {
        let base_font = font(self.family.clone());
        self.ranked
            .iter()
            .map(|row| {
                let item = &self.items[row.item].0;
                (
                    item.label.to_string(),
                    item.detail.to_string(),
                    detail_runs(item, &base_font, &self.palette)
                        .into_iter()
                        .map(|run| (run.len, run.color == rgb(self.palette.match_text).into()))
                        .collect(),
                )
            })
            .collect()
    }

    /// Move the highlighted row, clamped: a list that wraps is easier to lose.
    fn move_selection(&mut self, delta: isize) {
        if self.ranked.is_empty() {
            self.selected = 0;
            return;
        }
        let last = self.ranked.len() - 1;
        let moved = self.selected as isize + delta;
        self.selected = moved.clamp(0, last as isize) as usize;
    }

    /// The rows to draw: the window [`crate::list`] puts around the highlighted
    /// row. The same model the popup scrolls with, so neither widget can put its
    /// own selection outside its own panel.
    fn drawn(&self) -> std::ops::Range<usize> {
        crate::list::window(self.selected, self.ranked.len(), VISIBLE_ROWS)
    }
}

impl<T: Clone + 'static> Focusable for Picker<T> {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl<T: Clone + 'static> FieldOwner for Picker<T> {
    fn field(&self) -> &Field {
        &self.field
    }
    fn field_mut(&mut self) -> &mut Field {
        &mut self.field
    }

    fn palette(&self) -> &Rc<Palette> {
        &self.palette
    }

    fn family(&self) -> SharedString {
        self.family.clone()
    }

    fn size(&self) -> f32 {
        self.size
    }

    fn focus(&self) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl<T: Clone + 'static> EventEmitter<PickerEvent> for Picker<T> {}

impl<T: Clone + 'static> EntityInputHandler for Picker<T> {
    fn text_for_range(
        &mut self,
        range_utf16: Range<usize>,
        actual_range: &mut Option<Range<usize>>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<String> {
        let (text, used) = self.field.text_in_utf16(range_utf16);
        actual_range.replace(used);
        Some(text)
    }

    fn selected_text_range(
        &mut self,
        _ignore_disabled_input: bool,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        Some(self.field.caret_selection())
    }

    fn marked_text_range(
        &self,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Range<usize>> {
        None
    }

    fn unmark_text(&mut self, _window: &mut Window, _cx: &mut Context<Self>) {}

    fn replace_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        new_text: &str,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.field.replace_utf16(range_utf16, new_text);
        // Every keystroke narrows the list, which is the whole point of a picker.
        self.rerank();
        cx.notify();
        // The best row may have changed under the selection, so a picker that
        // previews what it points at has to be told.
        cx.emit(PickerEvent::Highlight);
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        new_text: &str,
        _new_selected_range: Option<Range<usize>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.replace_text_in_range(range_utf16, new_text, window, cx);
    }

    fn bounds_for_range(
        &mut self,
        range_utf16: Range<usize>,
        bounds: Bounds<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let offset = self.field.offset_from_utf16(range_utf16.start);
        let x = crate::field::PAD + (offset as f32 * approx_char_width());
        Some(Bounds::from_corners(
            gpui::point(bounds.left() + px(x), bounds.top()),
            gpui::point(bounds.left() + px(x + 8.), bounds.bottom()),
        ))
    }

    fn character_index_for_point(
        &mut self,
        point: Point<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<usize> {
        Some(
            self.field
                .utf16_index_for_x(f32::from(point.x), approx_char_width()),
        )
    }
}

/// The byte range of the query inside `label`, ignoring case: how a sourced
/// picker explains its rows. Only the first occurrence is marked, and a query
/// that is not in the label (it matched elsewhere in the row) marks nothing.
fn substring_ranges(label: &str, query: &str) -> Vec<(usize, usize)> {
    if query.is_empty() {
        return Vec::new();
    }
    let lower = label.to_lowercase();
    match lower.find(&query.to_lowercase()) {
        Some(start) => vec![(start, start + query.len())],
        None => Vec::new(),
    }
}

/// The runs a row paints for its detail: the note's own words stay dim, and the
/// part the query named comes forward in [`Palette::match_text`].
///
/// One producer on purpose. The row paints from here and the test accessor reads
/// from here, so a test that asks what a row shows asks what it paints rather than
/// what some parallel field claims it will paint. (gpui keeps a div's painted runs
/// to itself, so the wiring itself is the one thing this cannot check headlessly.)
fn detail_runs(item: &PickerItem, base_font: &Font, palette: &Palette) -> Vec<TextRun> {
    runs(
        item.detail.as_str(),
        &item.detail_ranges,
        base_font,
        palette,
        palette.ui_dim,
    )
}

/// The label split into `gpui::TextRun`s at the characters the query matched, so
/// a row shows *why* it matched. Matched characters are drawn in
/// [`Palette::match_text`] rather than on a box behind them: one run per stretch
/// of matched or unmatched text, in one text element, so the letters keep their
/// normal spacing.
///
/// The ranges are byte ranges the fuzzy matcher produced, so they land on
/// character boundaries and never overlap. They are one character long each -- a
/// matched word arrives as several adjacent ranges -- which is why they are
/// coalesced before the runs are built: a run per letter would break kerning and
/// line-breaking inside the word the user typed.
fn runs(
    label: &str,
    matched: &[(usize, usize)],
    base_font: &Font,
    palette: &Palette,
    base: u32,
) -> Vec<TextRun> {
    // (range, is a match) first, so neighbours of the same kind can merge.
    let mut parts: Vec<(Range<usize>, bool)> = Vec::new();
    let mut from = 0;
    for &(start, end) in matched {
        // A range that runs off the end of the text, or starts before the last
        // one ended, is a producer bug — and the producer that has one should
        // lose the highlight, not the window: gpui panics when the runs do not
        // add up to the text (bug report, 2026-11-27). Dropped rather than
        // clipped, so a highlight never claims half a word.
        if end > label.len() || start >= end || start < from {
            continue;
        }
        if start > from {
            parts.push((from..start, false));
        }
        match parts.last_mut() {
            Some(last) if last.1 && last.0.end == start => last.0.end = end,
            _ => parts.push((start..end, true)),
        }
        from = end;
    }
    if from < label.len() {
        parts.push((from..label.len(), false));
    }
    parts
        .into_iter()
        .map(|(range, is_match)| TextRun {
            len: range.len(),
            font: base_font.clone(),
            color: rgb(if is_match { palette.match_text } else { base }).into(),
            background_color: None,
            underline: None,
            strikethrough: None,
        })
        .collect()
}

impl<T: Clone + 'static> Render for Picker<T> {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let entity = cx.entity();
        let palette = Rc::clone(&self.palette);
        // Unlike the plain text children this replaces, a `TextRun` carries its
        // own font, so the rows ask for the editor's family -- the same one the
        // query field above them is drawn in. Their size still comes from the
        // surrounding text style.
        let base_font = font(self.family.clone());
        let rows_range = self.drawn();
        let rows: Vec<gpui::Stateful<gpui::Div>> = rows_range
            .clone()
            .map(|n| {
                let row = &self.ranked[n];
                let (item, _target) = &self.items[row.item];
                let hovered = entity.clone();
                let clicked = entity.clone();
                div()
                    .id(("picker-row", n))
                    // A row is what a click chooses, so the pointer says so; the
                    // panel is drawn over the note, whose IBeam would otherwise
                    // show through it.
                    .cursor(CursorStyle::PointingHand)
                    .flex()
                    .gap_2()
                    // Inset from the panel's border, so the highlight is a chip
                    // inside the panel rather than a band that runs into it, and the
                    // row's text lines up with the label and the footer above and
                    // below it.
                    .mx_1()
                    .px_1()
                    .py_0p5()
                    .rounded(CHIP_RADIUS)
                    // A raised panel's row takes the popup's hover role, not the
                    // chrome's: the highlight sits on `popup_bg`, and a `ui_*`
                    // highlight is tuned against `ui_bg` (`design-language.md` §5).
                    .when(n == self.selected, |d| {
                        d.bg(gpui::rgb(palette.popup_hover_bg))
                    })
                    .child(StyledText::new(item.label.clone()).with_runs(runs(
                        item.label.as_str(),
                        &row.label_ranges,
                        &base_font,
                        &palette,
                        palette.ui_fg,
                    )))
                    // The detail is dim, and what a search answer forwards out of
                    // the note is not: the same `match_text` a matched label gets,
                    // so a row reads as *note — and here is the line that says so*.
                    .child(
                        StyledText::new(item.detail.clone())
                            .with_runs(detail_runs(item, &base_font, &palette)),
                    )
                    // The pointer picks the row it is over, which is what makes a
                    // preview (the theme picker's) follow the mouse, and what makes
                    // a click mean the same thing `enter` would.
                    .on_mouse_move(move |_, _, cx| {
                        hovered.update(cx, |picker, cx| picker.hover_row(n, cx));
                    })
                    .on_click(move |_, _, cx| {
                        clicked.update(cx, |picker, cx| {
                            picker.hover_row(n, cx);
                            cx.emit(PickerEvent::Choose);
                        });
                    })
            })
            .collect();

        field_key_actions!(
            div()
                .key_context(CONTEXT)
                .track_focus(&self.focus_handle)
                .on_action(cx.listener(|this, _: &FieldSubmit, _window, cx| {
                    if this.chosen().is_some() {
                        cx.emit(PickerEvent::Choose);
                    }
                }))
                .on_action(cx.listener(|_, _: &FieldCancel, _window, cx| {
                    cx.emit(PickerEvent::Cancel);
                }))
                .on_action(cx.listener(|this, _: &FieldBackspace, _window, cx| {
                    this.field.backspace();
                    this.rerank();
                    cx.notify();
                    cx.emit(PickerEvent::Highlight);
                }))
                .on_action(cx.listener(|this, _: &FieldDelete, _window, cx| {
                    this.field.delete_forward();
                    this.rerank();
                    cx.notify();
                    cx.emit(PickerEvent::Highlight);
                }))
                // `ctrl-backspace`: the word before the caret, the same boundary the
                // note editor deletes.
                .on_action(cx.listener(|this, _: &FieldDeleteWordBack, _window, cx| {
                    this.field.delete_word_back();
                    this.rerank();
                    cx.notify();
                    cx.emit(PickerEvent::Highlight);
                }))
                .on_action(cx.listener(|this, _: &FieldLeft, _window, cx| {
                    this.field.step_caret(-1);
                    cx.notify();
                }))
                .on_action(cx.listener(|this, _: &FieldRight, _window, cx| {
                    this.field.step_caret(1);
                    cx.notify();
                }))
                .on_action(cx.listener(|this, _: &PickerUp, _window, cx| {
                    this.move_selection(-1);
                    cx.notify();
                    cx.emit(PickerEvent::Highlight);
                }))
                .on_action(cx.listener(|this, _: &PickerDown, _window, cx| {
                    this.move_selection(1);
                    cx.notify();
                    cx.emit(PickerEvent::Highlight);
                }))
                .border_1()
                .border_color(gpui::rgb(palette.popup_border))
                // The same corner as every other chip in the window. gpui draws the
                // border with it, so the panel's outline stays one shape.
                .rounded(CHIP_RADIUS)
                // Opaque, because the picker *overlays* the note: a panel that lets
                // the text through is unreadable, which is the price of not pushing
                // the note down. It is raised, so it takes the popup pair rather than
                // the chrome pair: the panel must read as being above the note, not as
                // more of the same surface (`design-language.md` §5).
                .bg(gpui::rgb(palette.popup_bg))
                .child(
                    div()
                        .text_size(crate::style::TEXT_XS)
                        .px_2()
                        .pt_1()
                        .text_color(gpui::rgb(palette.ui_dim))
                        .child(self.label.clone()),
                )
                .child(div().px_2().py_1().child(FieldElement::new(entity)))
                .children(rows)
                .child(
                    div()
                        .text_size(crate::style::TEXT_XS)
                        .px_2()
                        .py_1()
                        .text_color(gpui::rgb(palette.ui_dim))
                        .child(format!(
                            "{} of {} matching",
                            if self.ranked.is_empty() {
                                0
                            } else {
                                self.selected + 1
                            },
                            self.matches()
                        )),
                ),
            cx,
            Self::field_text_changed
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What each run is: how many bytes it covers and whether it was painted as
    /// a match rather than as ordinary row text.
    fn painted(label: &str, matched: &[(usize, usize)], palette: &Palette) -> Vec<(usize, bool)> {
        runs(label, matched, &font("monospace"), palette, palette.ui_fg)
            .into_iter()
            .map(|r| (r.len, r.color == rgb(palette.match_text).into()))
            .collect()
    }

    /// The same helper serves a dim detail, and the row's evidence depends on it:
    /// the note's words stay dim and only the part the query named comes forward.
    #[test]
    fn a_forwarded_span_is_the_only_bright_part_of_a_dim_detail() {
        let palette = Palette::DEFAULT;
        let detail = "tags: [monster, goblinoid] · notes";
        let runs = runs(
            detail,
            &[(7, 14)],
            &font("monospace"),
            &palette,
            palette.ui_dim,
        );
        let painted: Vec<(usize, gpui::Hsla)> = runs.iter().map(|r| (r.len, r.color)).collect();
        assert_eq!(
            painted,
            vec![
                (7, rgb(palette.ui_dim).into()),     // `tags: [`
                (7, rgb(palette.match_text).into()), // `monster`
                (21, rgb(palette.ui_dim).into()),    // `, goblinoid] · notes`
            ],
            "{painted:?}"
        );
    }

    /// An empty query leaves the row as one run of ordinary text, which is also
    /// the case for a row that matched only in its search text, not its label.
    #[test]
    fn a_row_that_matched_nothing_in_its_label_is_one_run() {
        let palette = Palette::DEFAULT;
        assert_eq!(painted("Welcome.md", &[], &palette), vec![(10, false)]);
    }

    /// The matcher returns one range per character, so a matched word arrives as
    /// a heap of adjacent ones. They have to become one run: a run per letter is
    /// what put gaps inside matched words.
    #[test]
    fn adjacent_matches_are_merged_into_one_run() {
        let palette = Palette::DEFAULT;
        assert_eq!(
            painted("New note", &[(0, 1), (1, 2), (2, 3)], &palette),
            vec![(3, true), (5, false)]
        );
    }

    /// Matches that are not next to each other stay separate, so the letters in
    /// between keep the row's own colour.
    #[test]
    fn a_match_in_the_middle_splits_the_row_into_three_runs() {
        let palette = Palette::DEFAULT;
        assert_eq!(
            painted("Note Book", &[(0, 1), (5, 6)], &palette),
            vec![(1, true), (4, false), (1, true), (3, false)]
        );
    }

    /// Runs are counted in bytes, like the ranges they come from, so a match on a
    /// multi-byte letter covers the whole letter.
    #[test]
    fn a_match_on_a_multibyte_letter_is_whole() {
        let palette = Palette::DEFAULT;
        assert_eq!(
            painted("caf\u{e9} note", &[(3, 5)], &palette),
            vec![(3, false), (2, true), (5, false)]
        );
    }

    /// A range that runs off the end of the text is a producer bug, and the
    /// guard is that the row loses the highlight rather than the window: gpui
    /// panics when the runs do not add up to the text (bug report, 2026-11-27).
    /// The out-of-range range is dropped; the sound one before it survives.
    #[test]
    fn a_range_past_the_end_of_the_text_is_dropped_not_painted() {
        let palette = Palette::DEFAULT;
        // "- monster" is 9 bytes; (4, 11) is the untrimmed line's range left
        // unshifted — the exact shape that crashed the search picker.
        assert_eq!(painted("- monster", &[(0, 1), (4, 11)], &palette), {
            vec![(1, true), (8, false)]
        });
    }
}
