//! The session file: what the vault looked like last time (roadmap P1.8).
//!
//! The shape is the config's, applied to window state: an incremental JSON file
//! in `.shale/`, every field optional, written atomically. What goes in it is
//! What goes in it is
//! what the *user chose inside a window* and no other place remembers — the
//! open note and where they stood in it, the tree's open folders, the view,
//! focus mode and its scope, typewriter scroll, the jump chain, and the graph
//! tab's camera and filter. What stays out
//! is what the config owns (settings edited by hand) and what the index owns
//! (anything derived from the notes).
//!
//! Two beats write it: the autosave's pause and every graceful exit (`:q`, the
//! window manager's close, a termination signal). Restore happens once, in
//! [`Workspace::new`], before the first frame — so the window comes up on the
//! note the user was reading, not on an empty editor they have to navigate back
//! to. A session file that cannot be parsed is a log line and a fresh start:
//! forgotten state is sad, a window that will not open is worse.

use gpui::Context;
use shale_core::Session;
use shale_core::graph::filter::GraphFilter;
use shale_core::session::{
    GraphFilterSeat, Jump as CoreJump, PaneSeat as CorePaneSeat, Tab as CoreTab,
};

use super::Workspace;
use crate::dim;
use crate::editor::View;

/// A pane's tabs in the shape the session file keeps them: a tab that names no note
/// and is not the graph is an empty tab, and an empty tab is nothing worth
/// remembering — which is also why a one-tab window and an empty one look the same in
/// the file.
fn tab_seats(state: Vec<super::tabs::TabState>) -> Vec<CoreTab> {
    state
        .into_iter()
        .filter(|tab| tab.path.is_some() || tab.graph)
        .map(|tab| CoreTab {
            path: tab.path,
            view: tab.view,
            pinned: tab.pinned,
            graph: tab.graph,
            camera: tab.camera,
            mode: tab.mode,
            orientation: tab.orientation,
        })
        .collect()
}

/// The window's graph filter as a session seat, or `None` while it is the default.
///
/// Absent is the same answer as everything-on, so writing the seat only when it
/// differs keeps the file incremental — and it is what lets a session written before
/// the filter panel exist restore a graph with everything on. `folder` is left out of
/// both directions: it is M3's scope, nothing sets it yet, and a seat that cannot be
/// produced should not be one that can be read.
fn filter_seat(filter: &GraphFilter) -> Option<GraphFilterSeat> {
    let seat = GraphFilterSeat {
        orphans: filter.orphans,
        existing_only: filter.existing_only,
        tags: filter.tags,
        // A field the user opened and left empty is not a filter, and a session file
        // that says `"search": ""` reads like one that does.
        search: filter
            .search
            .clone()
            .filter(|query| !query.trim().is_empty()),
        local: filter.local.as_ref().map(|scope| scope.depth),
        // The name, not the answer: the file is the authority, and the next window asks
        // it again rather than inheriting a set of paths that may have gone stale.
        lens: filter.lens.as_ref().map(|scope| scope.name.clone()),
    };
    (seat != GraphFilterSeat::default()).then_some(seat)
}

impl Workspace {
    /// Everything the next window should know, as of this frame.
    ///
    /// `pub(super)` rather than private so the test-only surface can report what a
    /// window would write; writing it stays this module's business.
    pub(super) fn capture_session(&self, cx: &mut Context<Self>) -> Session {
        // The seat: where the user was in the note on screen. The graph tab has no
        // buffer, so every one of these stays absent rather than remembering the
        // place in a note that was not on screen.
        let seat = self.editor().map(|editor| {
            editor.read_with(cx, |editor, _cx| {
                (
                    editor.cursor_offset(),
                    editor.scroll_y(),
                    editor.view().word().to_string(),
                    editor.focus_mode(),
                    editor.focus_scope().word().to_string(),
                    editor.typewriter(),
                )
            })
        });
        let (back, forward) = self.jumps.snapshot();
        let mut expanded: Vec<_> = self.expanded.iter().cloned().collect();
        expanded.sort();
        // An empty tab is not a tab worth restoring: it holds no note, and a session
        // file full of nulls is noise. One empty tab means "the window had nothing
        // open", which `open_note: None` already says. The graph tab is worth
        // restoring even with no path, because the graph is the thing that was open.
        let tabs = tab_seats(self.tab_state(cx));
        Session {
            open_note: self.note(),
            cursor: seat.as_ref().map(|seat| seat.0),
            scroll_y: seat.as_ref().map(|seat| seat.1),
            expanded,
            view: seat.as_ref().map(|seat| seat.2.clone()),
            focus: seat.as_ref().map(|seat| seat.3),
            focus_scope: seat.as_ref().map(|seat| seat.4.clone()),
            typewriter: seat.as_ref().map(|seat| seat.5),
            tree_visible: Some(self.tree_visible),
            sidebar_visible: Some(self.sidebar_visible),
            sidebar_view: Some(self.sidebar_view.word().to_string()),
            sidebar_pinned: self
                .sidebar_pinned
                .as_ref()
                // `/`-joined, like every other path this file holds: `display` would
                // write `\` on Windows and the pin would come back naming nothing.
                .map(shale_core::vault::rel_text),
            jumps_back: back
                .into_iter()
                .map(|jump| CoreJump {
                    path: jump.path,
                    cursor: jump.cursor,
                })
                .collect(),
            jumps_forward: forward
                .into_iter()
                .map(|jump| CoreJump {
                    path: jump.path,
                    cursor: jump.cursor,
                })
                .collect(),
            tabs,
            active_tab: Some(self.pane().active),
            // Every pane's tabs, in tree order, and the tree itself (roadmap P3.2):
            // the two `tabs` fields above describe the pane that has the keyboard, and
            // a window with a split would otherwise forget the other panes entirely.
            panes: self
                .panes
                .iter()
                .map(|pane| CorePaneSeat {
                    tabs: tab_seats(pane.tab_state(cx)),
                    active_tab: Some(pane.active),
                })
                .collect(),
            layout: Some(self.layout.seat()),
            active_pane: Some(self.active_pane),
            graph_filter: filter_seat(&self.graph_filter),
            // The frame goes in at save time, from the bounds render keeps
            // current — capture is about the room, not the window around it.
            window: None,
        }
    }

    /// Write this window's slot of the session file. Best-effort like
    /// everything that is not the notes: a session that did not reach the disk
    /// is tomorrow's shrug, not a reason to fail the save or the exit that
    /// triggered it. The other windows' slots ride along untouched — the
    /// vault's services own the file, each window only ever writes its own
    /// room, and the frame it sat in goes in with it.
    pub(crate) fn save_session(&self, cx: &mut Context<Self>) {
        let mut session = self.capture_session(cx);
        session.window = self.last_bounds.clone();
        self._services
            .update(cx, |s, _| s.put_session(self.session_slot, session));
    }

    /// The window's frame as the session stores it: the rect, and whether it
    /// was maximized (whose rect is the restore size, which is exactly what
    /// the platform wants back).
    pub(crate) fn geom_of(window: &gpui::Window) -> shale_core::session::WindowGeom {
        let (bounds, maximized) = match window.window_bounds() {
            gpui::WindowBounds::Windowed(b) => (b, false),
            gpui::WindowBounds::Maximized(b) | gpui::WindowBounds::Fullscreen(b) => (b, true),
        };
        shale_core::session::WindowGeom {
            x: f32::from(bounds.origin.x),
            y: f32::from(bounds.origin.y),
            w: f32::from(bounds.size.width),
            h: f32::from(bounds.size.height),
            maximized,
        }
    }

    /// One tab of a restored session, in whichever pane currently has the keyboard.
    ///
    /// Each tab comes through the same door an interactive open uses (`:graph`,
    /// `ctrl-t`), so a restored tab is wired up exactly as a new one would be.
    fn restore_tab(&mut self, tab: &CoreTab, cx: &mut Context<Self>) {
        if tab.graph {
            // The graph tab comes through the same door `:graph` uses, so its index is
            // built exactly as an interactive open would build it — and the
            // one-per-window rule means a file that somehow names two graph tabs
            // restores one.
            self.open_graph(cx);
            // The space first: the sim has to be running in it before the tab's first
            // frame, so the graph opens three-dimensional rather than flat for one
            // frame and turned on the next (roadmap P3.6).
            if let Some(mode) = tab.mode.as_deref() {
                self.graph_restore_mode(
                    if mode == "3d" {
                        crate::graph::Dim::Three
                    } else {
                        crate::graph::Dim::Two
                    },
                    cx,
                );
            }
            // Where the user had left the view. Set before anything is painted, so the
            // first frame uses their camera rather than a fresh fit that the next frame
            // would have to undo.
            if let (Some(seat), Some(view)) = (tab.camera, self.graph_view().cloned()) {
                view.update(cx, |view, _cx| {
                    view.set_camera(Some(shale_core::graph::geom::Camera::new(
                        seat.pan, seat.zoom,
                    )))
                });
            }
            // The projected view's angle, and only its angle: the framing comes back
            // from the layout rather than from the file, which is what keeps a restored
            // 3D view from opening on a screenful of nothing.
            if let (Some(angle), Some(view)) = (tab.orientation, self.graph_view().cloned()) {
                view.update(cx, |view, _cx| {
                    view.set_orientation(Some((angle.yaw, angle.pitch)))
                });
            }
            return;
        }
        let Some(path) = tab.path.as_ref() else {
            return;
        };
        self.add_tab(cx);
        // The pin belongs to the tab, not to the note, so it is set whether or not the
        // note is still there: a restored tab whose note was deleted keeps the mark
        // rather than silently becoming replaceable again.
        if tab.pinned {
            let active = self.pane().active;
            self.pane_mut().tabs[active].pinned = true;
        }
        if self.vault.exists(path) {
            self.load_note(path, super::notes::Load::Here, cx);
            // Each tab keeps the view it was in: one note left in raw mode to read
            // another in preview is the point of the per-tab editor.
            if let Some(editor) = self.editor().cloned() {
                editor.update(cx, |editor, cx| {
                    editor.set_view(View::from_word(&tab.view), cx)
                });
            }
        }
    }

    /// Put the window back the way the window that stood in this slot left
    /// it, if the session file says how. Called once from
    /// [`Workspace::from_services`], after the slot is claimed.
    ///
    /// The order is the note first (its buffer has to exist before a cursor, a
    /// scroll or the read-only half of preview can mean anything), then the
    /// frame's decisions, then the jump chain — and the note opens through
    /// `load_note`, not `open_note`, because restoring a seat is not a jump and
    /// must not push the restored chain around.
    pub(super) fn restore_session(&mut self, cx: &mut Context<Self>) {
        // The services read the file once at startup; a slot past the end (or
        // a fresh vault) is simply nothing to restore.
        let session = self
            ._services
            .read_with(cx, |s, _| s.session_at(self.session_slot))
            .unwrap_or_default();
        if session == Session::default() {
            return;
        }

        self.expanded = session.expanded.iter().cloned().collect();

        // The tree, before any frame is drawn: a window that opens with its sidebar
        // away should never have had one painted first to move it out of the way.
        if let Some(visible) = session.tree_visible {
            self.tree_visible = visible;
        }

        // The right-hand strip, same place in the order and for the same reason: a
        // window that opens with the strip away should never have had one painted first
        // to move it out of the way. The view is restored by its word, and a word this
        // build does not know falls back to the outline rather than failing the file
        // (sidebar-plan.md EDGE-S3).
        if let Some(visible) = session.sidebar_visible {
            self.sidebar_visible = visible;
        }
        if let Some(word) = session.sidebar_view.as_deref() {
            self.sidebar_view = crate::sidebar::View::from_word(word).unwrap_or_default();
        }
        // The pin, in the same spelling the tabs use — repaired through `portable_rel`
        // so a file written by a Windows Shale restores here too. A pin to a note that
        // has since been deleted is kept rather than dropped: the strip reports the read
        // failure the same way a restored tab does, which is louder and more honest than
        // quietly deciding the user did not mean it.
        if let Some(pinned) = session.sidebar_pinned.as_deref() {
            self.sidebar_pinned = Some(shale_core::session::portable_rel(pinned));
        }

        // The graph filter, before any tab is opened: the graph tab's first frame is
        // built from the window's filter, so a seat that arrives afterwards would be
        // restored into a picture that had already been laid out without it.
        let mut restored_local = None;
        if let Some(seat) = session.graph_filter.as_ref() {
            restored_local = seat.local;
            self.graph_filter = GraphFilter {
                // The depth is restored below, once a note is on screen to be the centre.
                local: None,
                orphans: seat.orphans,
                existing_only: seat.existing_only,
                tags: seat.tags,
                search: seat.search.clone(),
                // Not in the seat: the answer belongs to the index as it is now, so the
                // line is asked again below rather than a set of paths inherited.
                query: None,
                folder: None,
                lens: None,
            };
            // The lens is the one part of the seat that has to be *asked* rather than
            // copied: the seat holds a name, and the answer belongs to the file and the
            // index as they are now (EDGE-L1). This still happens before any tab opens,
            // so the graph tab's first frame is laid out under the lens.
            if let Some(name) = seat.lens.as_deref() {
                self.restore_lens(name, cx);
            }
            // The line is asked too, in the same spirit: the seat holds what was typed and
            // the answer belongs to the index. Only when the graph is already built —
            // before the first pass lands, an answer of "nothing" would paint an empty
            // picture for a moment, and [`Workspace::query_follow`] answers it properly
            // when the pass does land.
            if self.graph.is_some()
                && let Some(sentence) = self.ask_filter_line()
            {
                // No strip is on screen to draw a refusal, so the bar is the only
                // place left for one.
                self.say(sentence, cx);
            }
        }

        // The panes before the tabs: every tab goes to the pane that held it, so the
        // tree has to exist first (roadmap P3.2). A file with no `panes` describes one
        // pane, which is what the window already is.
        let seats = session.pane_seats();
        if seats.len() > 1 {
            match session
                .layout
                .as_ref()
                .and_then(|layout| super::panes::Node::from_seat(layout, seats.len()))
            {
                Some(node) => {
                    self.layout = node;
                    self.panes = (0..seats.len())
                        .map(|_| super::tabs::Pane::new(Vec::new()))
                        .collect();
                }
                None => tracing::warn!(
                    "the session's pane tree does not describe its {} panes; opening one pane",
                    seats.len()
                ),
            }
        }

        // The tabs, left to right within each pane (roadmap P3.1). A session file
        // written before tabs have none, and the `open_note` branch below is that case
        // — which is also what a one-tab session writes today, so the two agree.
        let had_tabs = seats.iter().any(|seat| !seat.tabs.is_empty());
        if had_tabs {
            for (ix, seat) in seats.iter().enumerate() {
                // Every door below works on the pane that has the keyboard, so the
                // restore walks the panes in tree order, one at a time. Clamped,
                // because a file whose tree was dropped has more seats than panes.
                self.active_pane = ix.min(self.panes.len() - 1);
                for tab in seat.tabs.iter() {
                    self.restore_tab(tab, cx);
                }
                // A note deleted since last time is not a session, it is a memory, so
                // its tab goes — and with it the empty tab the pane started with. Each
                // pane keeps the at-least-one-tab invariant either way.
                self.pane_mut()
                    .tabs
                    .retain(|tab| tab.path().is_some() || tab.is_graph());
                if self.pane().tabs.is_empty() {
                    self.add_tab(cx);
                }
                self.pane_mut().active =
                    seat.active_tab.unwrap_or(0).min(self.pane().tabs.len() - 1);
            }
            self.active_pane = session.active_pane.unwrap_or(0).min(self.panes.len() - 1);
            self.mark_note_mru(cx);
            // The cursor and scroll belong to the tab that had the keyboard: the
            // session remembers one seat, the one the user was looking at — in the pane
            // that had the keyboard. With the graph on screen there is no seat to put
            // back.
            if let Some(offset) = session.cursor
                && let Some(editor) = self.editor().cloned()
            {
                editor.update(cx, |editor, cx| {
                    editor.restore_place(offset, session.scroll_y, cx)
                });
            }
        } else if let Some(note) = session.open_note.as_ref() {
            // A note deleted since last time is not a session, it is a memory;
            // the window opens with nothing rather than an error on frame one.
            if self.vault.exists(note) {
                self.load_note(note, super::notes::Load::Here, cx);
                if self.note().as_deref() == Some(note.as_path())
                    && let Some(offset) = session.cursor
                    && let Some(editor) = self.editor().cloned()
                {
                    editor.update(cx, |editor, cx| {
                        editor.restore_place(offset, session.scroll_y, cx)
                    });
                }
            }
        }

        // The never-empty invariant, restored along with the tree: every pane needs a
        // tab, because `Pane::active_tab` is total only while that holds. A pane the
        // file left blank — every note closed before the window quit — has none until
        // this says otherwise, and the first look at it used to panic. The same door
        // startup and `ctrl-t` use, so the tab is wired up like any other.
        let keyboard = self.active_pane;
        for ix in 0..self.panes.len() {
            if self.panes[ix].tabs.is_empty() {
                self.active_pane = ix;
                self.add_tab(cx);
            }
        }
        self.active_pane = keyboard;

        // The local graph's depth, restored last: its scope is a neighbourhood *around a
        // note*, and until the tabs are back there is no note to be the centre of it.
        if let Some(depth) = restored_local {
            self.graph_local(Some(depth), cx);
        }

        // Focus mode and typewriter scroll are the frame's decisions rather than the
        // note's, so they land on the tab that had the keyboard. With tabs open the
        // other tabs start as the editor's defaults have them; per-tab focus is a
        // P3.2 question, since it is the same question a pane asks. The graph tab has
        // neither, so there is nothing to land them on.
        if let Some(editor) = self.editor().cloned() {
            editor.update(cx, |editor, cx| {
                // The view is a tab's own, and the loop above already handed each tab the
                // view it was left in. `session.view` is the pre-tab field: it is only
                // read when there were no tabs to ask, where it describes the one tab.
                if !had_tabs && let Some(view) = session.view.as_deref() {
                    editor.set_view(View::from_word(view), cx);
                }
                if session.focus == Some(true) {
                    editor.set_focus_mode(true, cx);
                }
                if let Some(scope) = session.focus_scope.as_deref() {
                    editor.set_focus_scope(dim::Scope::from_word(scope), cx);
                }
                if session.typewriter == Some(true) {
                    editor.set_typewriter(true, cx);
                }
            });
        }

        let back = session
            .jumps_back
            .into_iter()
            .map(|jump| super::jumps::Jump {
                path: jump.path,
                cursor: jump.cursor,
            })
            .collect();
        let forward = session
            .jumps_forward
            .into_iter()
            .map(|jump| super::jumps::Jump {
                path: jump.path,
                cursor: jump.cursor,
            })
            .collect();
        self.jumps.restore(back, forward);

        // Folders come back closed unless the session says otherwise, so the note the
        // window is standing on has to have its path opened or it would be a row that
        // does not exist.
        if let Some(path) = self.note() {
            self.expand_ancestors(&path);
        }
    }
}
