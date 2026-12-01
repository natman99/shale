//! Watching the scroller's box from inside the paint, so the note re-wraps the frame a
//! panel moves the column under it.
//!
//! Soft wrap measures against `ScrollHandle::bounds()`, and gpui writes that field during
//! the scroller div's **paint** (`elements/div.rs`'s `clamp_scroll_position`), which is
//! after the view's `render` has already chosen the break points. So a render always sees
//! the previous frame's width. While the layout is standing still that is invisible.
//!
//! A panel toggle, a split or a window resize dirties the *workspace*, and nothing dirties
//! the note. The note is rendered one last time — at the old width, because the new box is
//! not on record yet — and then the window goes idle with the text broken where the old
//! column used to end. It catches up only when the next keystroke happens to re-render the
//! view. Checking the width in `render` cannot see this: at that moment the width has not
//! changed yet, it only changes in the frame that never comes.
//!
//! The one place in the frame that can see the new box is after the scroller has painted.
//! gpui records the handle's bounds before it paints that div's children, so a zero-size
//! child of the scroller is exactly that place: it compares the box against the width the
//! note last wrapped at and, when they differ, asks for the single extra frame the
//! re-measure needs. It cannot loop — the re-run sees its own width.

use gpui::{
    App, Bounds, Element, ElementId, Entity, GlobalElementId, InspectorElementId, IntoElement,
    LayoutId, Pixels, Style as ElementStyle, Window, px,
};

use super::MarkdownEditor;

/// The watcher. Built once per render as a child of the scroller; it takes no space and
/// paints nothing.
pub(crate) struct ScrollerWatch {
    editor: Entity<MarkdownEditor>,
}

impl ScrollerWatch {
    pub(crate) fn new(editor: Entity<MarkdownEditor>) -> Self {
        Self { editor }
    }
}

impl IntoElement for ScrollerWatch {
    type Element = Self;

    fn into_element(self) -> Self::Element {
        self
    }
}

impl Element for ScrollerWatch {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let mut style = ElementStyle::default();
        style.size.width = px(0.).into();
        style.size.height = px(0.).into();
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        _window: &mut Window,
        _cx: &mut App,
    ) -> Self::PrepaintState {
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        _prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        // The scroller has painted by now, so its handle carries this frame's box.
        let editor = self.editor.entity_id();
        if self.editor.update(cx, |editor, _| editor.scroller_moved()) {
            // Not `cx.notify(editor)`: an invalidation raised mid-draw is dropped.
            // `WindowInvalidator::invalidate_view` files the entity in `dirty_views`
            // but only sets the window's dirty flag — the thing the frame loop parks
            // on — when `draw_phase` is `None`, and in here it is `Paint`. The note
            // would stay wrapped to the dead column until some unrelated event woke
            // the window, which is the bug this element exists to fix. Asking for the
            // next frame wakes the platform now and lands the invalidation later, in a
            // callback that runs before the loop decides whether to draw.
            window.on_next_frame(move |_window, cx| cx.notify(editor));
        }
    }
}
