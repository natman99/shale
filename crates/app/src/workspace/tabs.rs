//! Tabs: one note per tab, and the editor that holds it (roadmap P3.1).
//!
//! **The editor belongs to the tab.** The alternative — one editor whose text is
//! swapped when the tab changes — is less code and worse behaviour: the cursor, the
//! scroll, the folds, the view the note is in and the undo history all live in the
//! editor, so swapping text would undo *another note's* edits when the user pressed
//! `u`. A tab gets its own [`MarkdownEditor`] and keeps everything the user made in
//! it, which is also what makes a per-tab view (this tab raw, that one preview) fall
//! out for free rather than needing a second table of per-note state.
//!
//! **A tab is a note, and opening a note that is already open goes to its tab.**
//! That is Obsidian's rule, and it is what stops following three links from making
//! three tabs. New tabs come from being asked for: `ctrl-t` for a blank one,
//! `:tabnew` / `:tabedit` for the note in hand, or a middle click on a tab's `×`…
//! which closes it. Two tabs may hold the same note — that is the "read the top of
//! this note while I edit the bottom of it" case, and it is why the tab's identity is
//! an id rather than its path.
//!
//! **There is always at least one tab.** Closing the last one leaves an empty tab
//! (no path, no text) rather than an empty window, which is what a window on an empty
//! vault starts with too. That invariant is what lets [`Workspace::editor`] be total
//! instead of optional, and it is why closing a tab is "remove it, or clear it if it
//! was the only one".
//!
//! Not here yet, and deliberately: per-tab jump chains and per-tab checker answers
//! (both are window-level today, and P3.2's panes will want the same decision), and
//! a tab bar that scrolls when there are more tabs than fit — they share the width
//! and ellipsis instead.

use std::path::{Path, PathBuf};
use std::rc::Rc;

use gpui::{Context, Entity, Focusable, SharedString, Subscription, Task, Window, prelude::*};
use shale_core::vault::rel_text;

use crate::acts::{PinTab, TabBlank, TabClose, TabNew, TabNext, TabOnly, TabPrev};
use crate::editor::{EditorEvent, MarkdownEditor, View};
use crate::note::Note;

use super::Workspace;

/// One tab: a note, and the editor holding it — or the vault's graph.
pub(crate) struct Tab {
    /// Stable identity. A tab's *index* moves when another tab closes, and the
    /// editor's subscription outlives that, so the subscription carries the id and
    /// the window looks the tab up by it.
    pub(crate) id: usize,
    /// What the tab holds.
    pub(crate) content: TabContent,
    /// Bumped by every edit in this tab. The debounce below writes only if the number
    /// it was started with is still the current one, so a burst of typing becomes one
    /// write at the end of the pause. Per tab, because a note typed in one tab must
    /// not cancel another tab's pending write. Unused by the graph tab, which has no
    /// note to write.
    pub(crate) autosave_seq: u64,
    /// This tab's autosave countdown. Replacing it drops the old one.
    pub(crate) _autosave: Option<Task<()>>,
    /// **"Do not replace me."** A jump — a wiki-link, a picker row, a backlink row,
    /// `ctrl-o` — normally reads the arriving note into the tab on screen, which is
    /// safe while that tab is written or has another view somewhere. A pinned tab is
    /// never that tab: the arriving note opens a new tab and this one keeps what it
    /// holds (`:pin`, roadmap P4.13a). It is not a lock on the note: a door that asks
    /// for the note this tab already holds still comes here, because that is not a
    /// replacement.
    pub(crate) pinned: bool,
}

/// What a tab holds. The graph tab is why [`Workspace::editor`] is optional: with the
/// graph on screen the checker, the `/` search, the dirty dot and the word badge have
/// nothing to act on, and saying so is better than a hidden empty editor pretending
/// there is a note (roadmap P3.4, integration contract).
pub(crate) enum TabContent {
    /// A note, and the editor holding it.
    Note {
        /// The note this tab holds. `None` is the empty tab: what closing the last tab
        /// leaves behind, and what a window over an empty vault starts with.
        path: Option<PathBuf>,
        /// The editor. Owned by the tab, so the cursor, scroll, folds, view and undo
        /// history are the ones the user left in this tab.
        editor: Entity<MarkdownEditor>,
        /// The subscription that carries this editor's events to the window. Alive for
        /// as long as the tab is (see [`Workspace::editor_event`]).
        _events: Subscription,
    },
    /// The vault's link graph. **One per window**: it is a simulation, and a second
    /// view of the same vault wants the same positions, not its own physics.
    Graph(Entity<crate::graph::GraphView>),
}

impl Tab {
    /// The note this tab holds. `None` for an empty note tab, and for the graph.
    pub(crate) fn path(&self) -> Option<&Path> {
        match &self.content {
            TabContent::Note { path, .. } => path.as_deref(),
            TabContent::Graph(_) => None,
        }
    }

    /// The tab's editor, or `None` when the tab is the graph.
    pub(crate) fn editor(&self) -> Option<&Entity<MarkdownEditor>> {
        match &self.content {
            TabContent::Note { editor, .. } => Some(editor),
            TabContent::Graph(_) => None,
        }
    }

    /// Whether this tab is the graph.
    pub(crate) fn is_graph(&self) -> bool {
        matches!(self.content, TabContent::Graph(_))
    }
}

/// One pane: a row of tabs, and the one on screen (roadmap P3.2).
///
/// **The pane owns the tab bar.** P3.1 made the editor belong to the tab; P3.2
/// makes the tabs belong to a pane. Today every window has exactly one pane,
/// and every tab rule — always at least one tab, closing the last clears it,
/// the keyboard follows the frame — is a rule about *that pane*. Splitting the
/// window adds panes, not new tab rules: each pane keeps its own row, its own
/// frame, and its own note-most-recently-shown, and the window adds exactly one
/// idea of its own: which pane has the keyboard.
///
/// The split is deliberately at the data level first: the tab operations still
/// live on the `Workspace` (they reach the checker, the jumps, the review
/// strip), and they reach the tabs through [`Workspace::pane`] /
/// [`Workspace::pane_mut`]. That keeps P3.2a a pure refactor — one pane, the
/// exact behaviour P3.1 shipped — so the split commands land on a green suite.
pub(crate) struct Pane {
    /// The open tabs, left to right on this pane's bar. **Never empty** (the
    /// [`super`] module's invariant): closing the last one clears it.
    pub(crate) tabs: Vec<Tab>,
    /// Which tab is on screen in this pane: the note, the keyboard, the
    /// checker's answers and the status bar's numbers all mean "this tab".
    pub(crate) active: usize,
    /// The id of the note tab this pane was last on. Only the graph tab has no
    /// note to open into, and this is what decides where a note goes instead of
    /// it (see [`Workspace::note_tab`]). Per pane, because each pane decides
    /// its own "instead of".
    pub(crate) note_mru: Option<usize>,
}

impl Pane {
    /// A pane holding `tabs` with the first one on screen.
    pub(crate) fn new(tabs: Vec<Tab>) -> Self {
        Self {
            tabs,
            active: 0,
            note_mru: None,
        }
    }

    /// The tab on screen. The never-empty invariant makes this total.
    pub(crate) fn active_tab(&self) -> &Tab {
        &self.tabs[self.active]
    }
}

impl Workspace {
    /// The pane with the keyboard. Every tab operation reads and writes through
    /// this; with one pane (all panes today) it is the only pane.
    pub(crate) fn pane(&self) -> &Pane {
        &self.panes[self.active_pane]
    }

    /// The pane with the keyboard, for writing. See [`Workspace::pane`].
    pub(super) fn pane_mut(&mut self) -> &mut Pane {
        &mut self.panes[self.active_pane]
    }

    /// The editor of the tab on screen, or `None` when that tab is the graph. Every
    /// part of the window that talks to the note goes through this rather than holding
    /// an editor of its own, which is what keeps "the note" meaning "the note in this
    /// tab" everywhere at once — and what lets a graph tab simply have no answer.
    pub(crate) fn editor(&self) -> Option<&Entity<MarkdownEditor>> {
        self.pane().active_tab().editor()
    }

    /// The face the note is drawn in, which every panel that types text matches so a
    /// typed name looks like the text it will become. With the graph tab on screen
    /// there is no note to match, and the window's configured font is the nearest
    /// thing to it.
    pub(crate) fn note_font(&self, cx: &gpui::App) -> (SharedString, f32) {
        match self.editor() {
            Some(editor) => (editor.read(cx).font_family(), editor.read(cx).font_size()),
            None => (
                self.config.appearance.font_family.clone().into(),
                self.config.appearance.font_size,
            ),
        }
    }

    /// The note the command acts on, or a message saying there is none.
    ///
    /// The graph tab has no note, and a command that quietly did nothing reads as a
    /// binding that is broken. Saying "no note open" is the integration contract's
    /// answer for every command that needs a buffer (`graph-view-plan.md`).
    pub(crate) fn note_editor(&mut self, cx: &mut Context<Self>) -> Option<Entity<MarkdownEditor>> {
        match self.editor().cloned() {
            Some(editor) => Some(editor),
            None => {
                self.say("no note open", cx);
                cx.notify();
                None
            }
        }
    }

    /// The note the tab on screen holds, or `None` for an empty tab or the graph.
    pub(crate) fn note(&self) -> Option<PathBuf> {
        self.pane()
            .active_tab()
            .path()
            .map(|path| path.to_path_buf())
    }

    /// Which tab holds `path`, if one does. This is what makes opening a note that is
    /// already open a tab change rather than a second copy of the note.
    pub(super) fn tab_for_path(&self, path: &Path) -> Option<usize> {
        self.pane()
            .tabs
            .iter()
            .position(|tab| tab.path() == Some(path))
    }

    /// Which tab has this id, for the subscriptions that captured one.
    pub(super) fn tab_for_id(&self, id: usize) -> Option<usize> {
        self.pane().tabs.iter().position(|tab| tab.id == id)
    }

    /// Add a tab after the one on screen and make it the active one. The editor is
    /// empty and pathless when it arrives: what it holds is decided by the caller,
    /// which is also the point at which the note's text is read.
    pub(super) fn add_tab(&mut self, cx: &mut Context<Self>) -> usize {
        let id = self.tab_seq;
        self.tab_seq += 1;
        // The view the user is working in, which is what a tab opened from a note in
        // raw mode is opened in. There is no tab to ask yet only at startup, where
        // the editor's own default is the right answer.
        let view = self
            .pane()
            .tabs
            .get(self.pane().active)
            .and_then(|tab| tab.editor())
            .map(|editor| editor.read(cx).view())
            .unwrap_or(View::Live);
        let content = self.note_content(id, view, cx);
        let index = if self.pane().tabs.is_empty() {
            0
        } else {
            self.pane().active + 1
        };
        self.pane_mut().tabs.insert(
            index,
            Tab {
                id,
                content,
                autosave_seq: 0,
                _autosave: None,
                pinned: false,
            },
        );
        self.pane_mut().active = index;
        self.mark_note_mru(cx);
        // The new tab is the drawn one, so both the pointer's subscription and the
        // keyboard have to come here; neither path has a window, so the next frame is
        // asked for both.
        self.hover_stale = true;
        self.focus_stale = true;
        index
    }

    /// An empty note tab's content: a fresh editor, wired to the window exactly as
    /// [`add_tab`] wires one, and subscribed under `id`.
    ///
    /// Split out because a tab can *become* this without changing its id, which is what
    /// closing the last tab does to a graph tab: the subscriptions that captured the id
    /// keep pointing at the same tab.
    fn note_content(&self, id: usize, view: View, cx: &mut Context<Self>) -> TabContent {
        let editor = cx.new(MarkdownEditor::new);
        // Everything the window knows that an editor cannot discover for itself —
        // the vault, the attachments, the link names, the font, the palette — is
        // applied here, so a tab opened at any point in the session starts with the
        // settings the session is already using.
        editor.update(cx, |editor, cx| {
            editor.set_vault(
                Rc::clone(&self.vault),
                self.attachments.clone(),
                Path::new(&self.config.attachments.folder),
                cx,
            );
            editor.set_notes(Rc::clone(&self.notes), cx);
            editor.set_query_db(self.db.clone(), cx);
            // A tab that has no path yet can still hold `![[embeds]]`: they resolve
            // against the vault's notes, with no host for the loop chain until the tab
            // gets a name (roadmap P4.0a).
            editor.set_embed_context(
                None,
                self.entries.clone(),
                self.queries.clone(),
                self.aliases.clone(),
                cx,
            );
            editor.set_known_links(self.known.clone(), cx);
            editor.set_palette(Rc::clone(&self.palette), cx);
            editor.set_font_size(self.config.appearance.font_size, cx);
            editor.set_font_family(&self.config.appearance.font_family, cx);
            editor.set_view(view, cx);
        });
        let events = cx.subscribe(&editor, move |ws, _editor, event, cx| {
            ws.editor_event(id, event, cx)
        });
        TabContent::Note {
            path: None,
            editor,
            _events: events,
        }
    }

    /// Records which note tab the frame is on, which is what the graph tab's "where
    /// does a note open instead?" rule needs (see [`Workspace::note_tab`]). Called
    /// wherever `self.pane().active` is assigned.
    pub(super) fn mark_note_mru(&mut self, cx: &mut Context<Self>) {
        if !self.pane().active_tab().is_graph() {
            self.pane_mut().note_mru = Some(self.pane().active_tab().id);
            // A local graph follows the note the window is looking at.
            self.graph_local_follow(cx);
        }
    }

    /// The tab a note should open into, making it the one on screen.
    ///
    /// The graph tab is never the answer: it is a view over the whole vault, and a
    /// click on a link that turned it into a note would be the graph vanishing. So a
    /// note opened while the graph is on screen goes to the note tab the frame was
    /// most recently on, and to a new tab when the window holds none (integration
    /// contract, `graph-view-plan.md`).
    pub(super) fn note_tab(&mut self, cx: &mut Context<Self>) -> usize {
        if !self.pane().active_tab().is_graph() {
            return self.pane().active;
        }
        let index = self
            .pane()
            .note_mru
            .and_then(|id| self.tab_for_id(id))
            .unwrap_or_else(|| self.add_tab(cx));
        self.show_tab(index, cx);
        index
    }

    /// What the window does with an editor's news, which it can only decide by asking
    /// *which* tab that editor belongs to: an edit in the tab on screen re-checks the
    /// note and restarts its autosave, and an edit in a tab nobody is looking at only
    /// has to reach the disk.
    pub(super) fn editor_event(&mut self, id: usize, event: &EditorEvent, cx: &mut Context<Self>) {
        let Some(index) = self.tab_for_id(id) else {
            // The tab closed between the event and this call. Nothing to do: the
            // editor is on its way out with the tab.
            return;
        };
        let active = index == self.pane().active;
        match event {
            EditorEvent::FollowLink { target, anchor } => {
                self.follow_link(target, anchor.as_ref(), false, cx)
            }
            // `gD` ignores the anchor: the note it creates has no headings, and an
            // anchor must never leak into the name of a file (roadmap P4.6a).
            // A click inside an embed's body, or `ctrl-]` on its `![[…]]` line
            // (roadmap P4.0b). Both come here because opening the embedded note is
            // the window's job; the editor takes the caret back from there.
            EditorEvent::EnterEmbedAt { path, row } => {
                if !active {
                    self.show_tab(index, cx);
                }
                self.enter_embed_at(index, path, *row, cx);
            }
            EditorEvent::EmbedExited {
                path,
                dirty,
                reason,
            } => {
                // The status line is the window's, not the editor's: the editor knows
                // a caret left, and only the window knows what that means for a note
                // with no tab of its own (roadmap P4.0b).
                let stem = path
                    .file_stem()
                    .map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or_else(|| path.display().to_string());
                match reason {
                    Some(line) => self.say(line.clone(), cx),
                    None if *dirty => self.say(format!("{stem} has unsaved edits"), cx),
                    None => {}
                }
                // The checker follows the caret back out too. It has been holding the
                // embedded note, so the host's underlines are whatever it last said
                // about a different file: hand the host back and let it answer again.
                if let Some(path) = self.note() {
                    let text = self
                        .editor()
                        .map(|editor| editor.read_with(cx, |editor, _cx| editor.text()))
                        .unwrap_or_default();
                    self.checker_opened(&path, &text, cx);
                }
            }
            EditorEvent::CreateLink { target } => {
                // Only the tab on screen can be clicked or `gd`-ed, but a link
                // followed in a tab that is not on screen would otherwise edit the
                // wrong note, so it is brought on screen first.
                if !active {
                    self.show_tab(index, cx);
                }
                self.follow_link(target, None, true, cx);
            }
            EditorEvent::Changed => {
                self.queue_autosave(index, cx);
                // Ruling Q1: an embed the caret has just made dirty, with no tab of its
                // own, gets one. Before the autosave beat can reach it, and before the
                // dot on the host's tab is the only sign anything is unwritten.
                self.materialise_embed_tabs(index, cx);
                if active {
                    // The checker's copy of the note, and the search's byte offsets,
                    // both belong to the note on screen.
                    self.send_note_to_checker(cx);
                    self.refresh_search(cx);
                }
            }
            // Hover is answered by the subscription `attach_window` keeps on the tab
            // that is on screen, which is the one that has a window to act on.
            // The pointer's subscription answers this one, because it is the one that
            // holds a window to close a floating surface with.
            EditorEvent::DismissPreview => {}
            EditorEvent::Hovered { .. } => {}
            // The scroll belongs to the window's business: it is the window that places a
            // card or a panel over the note, and it hears about the wheel on its own.
            EditorEvent::Scrolled => {}
            // A capture is the window's, not the tab's: it owns the status line and
            // the vault's list of files. The tab's own work already ran, because the
            // embed the paste inserted goes through the same dirty path as a text
            // paste — so the autosave and the checker are already chasing it.
            EditorEvent::AttachmentCaptured { .. } | EditorEvent::AttachmentRefused { .. } => {}
            // A chip's receipt is the window's, not the tab's: the window owns the
            // status line, and the pointer's subscription says it. The edit itself
            // already ran inside the editor.
            EditorEvent::ChipSaid(_) => {}
            // A phantom row's tick is the window's: it resolves the note through the
            // registry, which a tab subscription cannot reach.
            EditorEvent::ChipTick { .. } => {}
        }
        cx.notify();
    }

    /// Make tab `index` the one on screen. The note itself is already loaded — that is
    /// what a per-tab editor means — so what a tab change owes is the same cleanup
    /// opening a note does: a popup and a search belong to the note they were made on.
    pub(super) fn show_tab(&mut self, index: usize, cx: &mut Context<Self>) {
        if index == self.pane().active || index >= self.pane().tabs.len() {
            return;
        }
        self.drop_popup(cx);
        self.clear_search(cx);
        self.pane_mut().active = index;
        self.mark_note_mru(cx);
        // The pointer can only hover over the note that is drawn, so the hover
        // subscription has to move with the frame. It needs a window, and this path
        // does not always have one, so the next frame is asked to do it.
        self.hover_stale = true;
        // For the same reason, the keyboard: the node that holds it is the drawn tab's
        // editor, and the entity it is sitting on is no longer in the tree.
        self.focus_stale = true;
        // The checker follows the note on screen, so its answers are the ones the
        // user can act on. `checker_opened` sends the new note and clears the old
        // note's diagnostics.
        if let Some(path) = self.note() {
            let text = self
                .editor()
                .map(|editor| editor.read_with(cx, |editor, _cx| editor.text()))
                .unwrap_or_default();
            self.checker_opened(&path, &text, cx);
            self.say(rel_text(&path), cx);
        } else {
            self.checker_closed(cx);
            // The graph tab has no note to name, so the bar says what is on screen.
            if self.pane().tabs[index].is_graph() {
                self.say("graph", cx);
            }
        }
        cx.notify();
    }

    /// Hand the keyboard to the tab on screen.
    ///
    /// A tab owns what it shows — a note tab its editor, the graph tab its view — so
    /// the node the keystrokes reach is the drawn tab's. After a tab change the focus
    /// tracker still points at the entity that is no longer drawn, and every keystroke
    /// after it is lost — which is why every path that moves the frame marks this owed,
    /// and the next frame pays it.
    pub(crate) fn focus_active_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.focus_stale = false;
        let focus = self.active_focus(cx);
        window.focus(&focus, cx);
    }

    /// The focus handle of the tab on screen: a note tab's editor, the graph tab's
    /// view. Every path that owes the keyboard to "wherever the user was working" asks
    /// for this rather than assuming it was the note.
    pub(super) fn active_focus(&self, cx: &mut Context<Self>) -> gpui::FocusHandle {
        match &self.pane().active_tab().content {
            TabContent::Note { editor, .. } => editor.read(cx).focus_handle(cx),
            // The graph's strip has its own keyboard while it is open, and the view is
            // the one that knows which of its two handles the user is working in.
            TabContent::Graph(view) => view.read(cx).focus_target(),
        }
    }

    /// Move the tab on screen by `by`, wrapping at the ends: a tab bar is usually a
    /// handful of tabs, and wrapping beats counting them. `gt`/`gT` and
    /// `:tabnext`/`:tabprev` all come here. The move is a jump (2026-12-07): the
    /// place being left goes on the chain.
    pub(super) fn select_tab(&mut self, by: isize, cx: &mut Context<Self>) {
        if self.pane().tabs.len() < 2 {
            self.say("only one tab", cx);
            cx.notify();
            return;
        }
        let next =
            (self.pane().active as isize + by).rem_euclid(self.pane().tabs.len() as isize) as usize;
        let going_to = self.pane().tabs[next].path().map(|p| p.to_path_buf());
        self.record_place(going_to.as_deref(), cx);
        self.show_tab(next, cx);
    }

    /// Close a tab: its note reaches the disk first if it is ahead of it, and the tab
    /// goes. Closing the only tab clears it instead, which is the empty tab a window
    /// starts with — the window does not close because a tab did.
    ///
    /// **A write that fails keeps the tab open.** The user can see the reason in the
    /// status bar, and a tab that closes on a failed write is work that vanished
    /// because of it.
    /// `write_first` is the difference between the doors: the tab's `×` and
    /// `:tabclose` owe the note a write, and `:q!` has been told in words to throw the
    /// edits away. `:q` reaches neither branch with a dirty tab — it refuses first.
    pub(super) fn close_tab(
        &mut self,
        index: usize,
        write_first: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if index >= self.pane().tabs.len() {
            return false;
        }
        // A tab holding a note writes it before it goes; an empty tab has nothing to
        // write, and nothing to fail at writing. The graph tab has no note either.
        if write_first
            && self.pane().tabs[index].path().is_some()
            && self.pane().tabs[index]
                .editor()
                .is_some_and(|editor| editor.read_with(cx, |editor, _cx| editor.is_dirty()))
        {
            self.write_tab(index, cx);
            if self.pane().tabs[index]
                .editor()
                .is_some_and(|editor| editor.read_with(cx, |editor, _cx| editor.is_dirty()))
            {
                cx.notify();
                return false;
            }
        }
        if self.pane().tabs.len() == 1 {
            if self.panes.len() > 1 {
                // The last tab in a pane closes the pane (the user's ruling, and
                // Obsidian's rule): a split should not fill up with panes nobody is
                // looking at. The last pane is the exception — see below — so a window
                // never quits because a tab closed.
                self.close_pane(write_first, window, cx);
                return true;
            }
            // The last tab of the last pane: cleared rather than removed, so the window
            // keeps its invariant and the user keeps a place to type. Closing the graph
            // tab leaves an empty *note* tab, because the thing to fall back to is a
            // place to write.
            self.clear_tab(0, cx);
            self.checker_closed(cx);
            self.say("no note open", cx);
        } else {
            self.pane_mut().tabs.remove(index);
            // The tab to the left, which is where the eye already is.
            self.pane_mut().active = index.min(self.pane().tabs.len() - 1);
            self.mark_note_mru(cx);
            self.hover_stale = true;
            self.focus_stale = true;
            self.drop_popup(cx);
            self.clear_search(cx);
            if let Some(path) = self.note() {
                let text = self
                    .editor()
                    .map(|editor| editor.read_with(cx, |editor, _cx| editor.text()))
                    .unwrap_or_default();
                self.checker_opened(&path, &text, cx);
            } else if !self.pane().active_tab().is_graph() {
                self.checker_closed(cx);
            }
        }
        cx.notify();
        true
    }

    /// Move a tab from another pane into the pane with the keyboard, whole.
    ///
    /// The tab owns its editor, so the cursor, the folds, the view and the undo history
    /// travel with it: this is a move, not a re-open. It is what **opening** a note
    /// another pane already shows does (the user's ruling of 2026-11-05) — the note
    /// comes to where the user is standing instead of dragging the keyboard across the
    /// window. Jumps are the exception since 2026-12-07: `ctrl-o`/`ctrl-i` land on the
    /// pane that holds the note rather than stealing the tab (see `step_jump`).
    ///
    /// The pane the tab came from is left with a blank tab, not with nothing: a pane is
    /// never empty, and a pane closing because a note was opened somewhere else is a
    /// side effect nobody asked for.
    pub(crate) fn steal_tab(&mut self, from: usize, index: usize, cx: &mut Context<Self>) {
        if from >= self.panes.len()
            || from == self.active_pane
            || index >= self.panes[from].tabs.len()
        {
            return;
        }
        let tab = self.panes[from].tabs.remove(index);
        // The pane the tab came from keeps a sane index: it is not the one with the
        // keyboard, so nothing else here would notice that its last tab went.
        self.panes[from].active = self.panes[from]
            .active
            .min(self.panes[from].tabs.len().saturating_sub(1));
        self.pane_mut().tabs.push(tab);
        self.pane_mut().active = self.pane().tabs.len() - 1;
        if self.panes[from].tabs.is_empty() {
            // Standing in the emptied pane for a moment, because `add_tab` is the door
            // that knows how a tab's editor gets wired up.
            let keyboard = self.active_pane;
            self.active_pane = from;
            self.add_tab(cx);
            self.active_pane = keyboard;
        }
        self.mark_note_mru(cx);
        self.hover_stale = true;
        self.focus_stale = true;
        // The checker follows what is on screen now. It is not closed for the pane the
        // tab left: the note it was showing is still open, one pane over.
        if let Some(path) = self.note() {
            let text = self
                .editor()
                .map(|editor| editor.read_with(cx, |editor, _cx| editor.text()))
                .unwrap_or_default();
            self.checker_opened(&path, &text, cx);
        }
        cx.notify();
    }

    /// Empty a tab without closing it: what `:tabonly` leaves, and what closing the
    /// last tab leaves. A graph tab cannot be emptied — an empty graph tab is a window
    /// with nothing in it — so it becomes a fresh empty *note* tab under the same id,
    /// which is the place to write the invariant asks for.
    pub(super) fn clear_tab(&mut self, index: usize, cx: &mut Context<Self>) {
        if self.pane().tabs[index].is_graph() {
            let id = self.pane().tabs[index].id;
            let content = self.note_content(id, View::Live, cx);
            let tab = &mut self.pane_mut().tabs[index];
            tab.content = content;
            tab.autosave_seq = 0;
            tab._autosave = None;
            return;
        }
        // The editor is taken out of the borrow before it is written to: the autosave
        // subscription lives on the same tab, and `self.pane().tabs` cannot be borrowed twice
        // to clear both.
        let editor = match &mut self.pane_mut().tabs[index].content {
            TabContent::Note { path, editor, .. } => {
                *path = None;
                editor.clone()
            }
            TabContent::Graph(_) => return,
        };
        self.pane_mut().tabs[index]._autosave = None;
        // The tab is given a blank note of its own rather than having its text
        // erased: the note it was holding belongs to the window, and another view
        // of it — a second tab, or from P4.0b an embed — would otherwise watch this
        // tab's `:only` wipe their note too. If nothing else holds it, it goes.
        editor.update(cx, |editor, cx| editor.set_note(Note::blank(), cx));
    }

    /// `:tabnew` / `:tabedit`: a new tab holding the note in hand. Two tabs on one
    /// note is the point — the same note read twice, each with its own scroll, folds
    /// and view mode. The text and the undo history are the note's, not the tab's (one
    /// file has one undo stack, and two copies of one file save over each other);
    /// the caret is the note's too for now, which is the one piece of per-tab state
    /// this refactor leaves shared — see `note.rs`. `ctrl-t` used to be this door;
    /// it makes a blank tab now (roadmap P4.22).
    pub(super) fn tab_new(&mut self, _: &TabNew, window: &mut Window, cx: &mut Context<Self>) {
        let path = self.note();
        let index = self.add_tab(cx);
        if let Some(path) = path.as_ref() {
            // The same buffer, not a second copy of the file: the new tab edits
            // what the tab it came from is editing (P4.17).
            if let Some(note) = self.note_entry(path, cx)
                && let TabContent::Note {
                    path: slot, editor, ..
                } = &mut self.pane_mut().tabs[index].content
            {
                *slot = Some(path.clone());
                editor.update(cx, |editor, cx| editor.set_note(note, cx));
            }
            // The view came from the tab it was opened from, and `set_view`
            // is what makes a preview tab read-only, so nothing else is owed
            // here.
            // A tab that could not be read exists and is empty rather than the
            // keystroke doing nothing: the status bar says why, and the user is
            // one `:e` away from a note.
        }
        self.say(format!("{} tabs", self.pane().tabs.len()), cx);
        // The keyboard comes here now rather than waiting for the next frame: this is
        // a keystroke the editor made, and the node it belongs to is the new tab's.
        self.focus_active_tab(window, cx);
        cx.notify();
    }

    /// `ctrl-t`: a new **blank** tab — no path, no text, the start block on screen.
    /// It is the tab a window on an empty vault starts with, made on demand: the
    /// reader is about to write a note that has no name yet, and the first line names
    /// it when the note is written out (roadmap P4.22). The blank tab is not a second
    /// kind of note: it is the same `path: None` tab the last `:tabclose` leaves
    /// behind.
    pub(super) fn tab_blank(&mut self, _: &TabBlank, window: &mut Window, cx: &mut Context<Self>) {
        // Leaving a note for a blank tab is a jump (2026-12-07): `ctrl-o` from the
        // blank tab walks back to the note the reader was just in.
        self.record_place(None, cx);
        self.add_tab(cx);
        self.say(format!("{} tabs", self.pane().tabs.len()), cx);
        self.focus_active_tab(window, cx);
        cx.notify();
    }

    /// `g t` / `:tabnext`. The keyboard is handed to the tab that arrived on screen:
    /// the keystroke that got here came from the tab that is leaving it.
    pub(super) fn tab_next(&mut self, _: &TabNext, window: &mut Window, cx: &mut Context<Self>) {
        self.select_tab(1, cx);
        self.focus_active_tab(window, cx);
    }

    /// `g T` / `:tabprev`: the other direction, and the same debt to the keyboard.
    pub(super) fn tab_prev(&mut self, _: &TabPrev, window: &mut Window, cx: &mut Context<Self>) {
        self.select_tab(-1, cx);
        self.focus_active_tab(window, cx);
    }

    /// `:tabclose`: close the tab on screen. Its note is written first, which is the
    /// same promise a quit makes with autosave on — a tab the user closes is not a
    /// wish to lose the note.
    pub(super) fn tab_close(&mut self, _: &TabClose, window: &mut Window, cx: &mut Context<Self>) {
        self.close_tab(self.pane().active, true, window, cx);
        self.focus_active_tab(window, cx);
    }

    /// `:pin` — **"do not replace me"** (roadmap P4.13a). While the tab on screen is
    /// pinned, a jump — a wiki-link, a picker row, a backlink row, `ctrl-o` — opens the
    /// arriving note in a **new** tab instead of reading it over this one. The other half
    /// of the rule is what the pin is *not*: it does not lock the note, so a door that
    /// asks for the note this tab already holds still comes here, and `:e other.md` still
    /// writes this tab's note and turns it around, because that is a request about this
    /// tab and not a jump arriving somewhere else.
    pub(super) fn toggle_tab_pin(
        &mut self,
        _: &PinTab,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let index = self.pane().active;
        if self.pane().tabs[index].is_graph() {
            // The graph tab is never the tab a jump reads over — `note_tab` moves the
            // frame off it first — so a pin there would be a mark promising nothing.
            self.say("the graph tab is never replaced by a jump", cx);
            cx.notify();
            return;
        }
        let tab = &mut self.pane_mut().tabs[index];
        tab.pinned = !tab.pinned;
        let pinned = tab.pinned;
        self.say(
            if pinned {
                "this tab is pinned — a jump opens a new tab"
            } else {
                "this tab is not pinned — a jump may read over it"
            },
            cx,
        );
        cx.notify();
    }

    /// `:tabonly`: close every tab but this one. The others' notes are written by the
    /// same rule `:tabclose` follows, and a tab whose write fails stays open.
    pub(super) fn tab_only(&mut self, _: &TabOnly, window: &mut Window, cx: &mut Context<Self>) {
        let keep = self.pane().active;
        let others: Vec<usize> = (0..self.pane().tabs.len()).filter(|n| *n != keep).collect();
        let mut closed = 0;
        for index in others.into_iter().rev() {
            if self.close_tab(index, true, window, cx) {
                closed += 1;
            }
        }
        if closed == 0 {
            self.say("nothing else to close", cx);
        }
        self.focus_active_tab(window, cx);
        cx.notify();
    }

    /// `:tabmove <n>`: the tab on screen goes to position `n`, which is how a tab bar
    /// gets ordered without dragging anything. The command line is the only door with
    /// a number in it, so it calls this directly rather than through an action — the
    /// same posture `:theme <name>` keeps.
    pub(super) fn move_tab(&mut self, to: usize, cx: &mut Context<Self>) {
        let from = self.pane().active;
        let to = to.min(self.pane().tabs.len() - 1);
        if from == to {
            self.say(
                format!("tab {} of {}", from + 1, self.pane().tabs.len()),
                cx,
            );
            return;
        }
        let tab = self.pane_mut().tabs.remove(from);
        self.pane_mut().tabs.insert(to, tab);
        self.pane_mut().active = to;
        self.say(format!("tab {} of {}", to + 1, self.pane().tabs.len()), cx);
        cx.notify();
    }

    /// The tab bar's own click: point at a tab and it is the note on screen, and the
    /// keyboard goes with it. The click is a jump (2026-12-07): the place being left
    /// goes on the chain, so `ctrl-o` walks back over the tab tour.
    pub(super) fn click_tab(&mut self, id: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(index) = self.tab_for_id(id) else {
            return;
        };
        let going_to = self.pane().tabs[index].path().map(|p| p.to_path_buf());
        self.record_place(going_to.as_deref(), cx);
        self.show_tab(index, cx);
        let handle = self.active_focus(cx);
        window.focus(&handle, cx);
    }

    /// The tab bar's middle click, and the `×` on a tab: close it. The keyboard has
    /// to be moved off a closed tab's editor for the same reason a tab change moves it
    /// on.
    pub(super) fn click_tab_close(
        &mut self,
        id: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(index) = self.tab_for_id(id) else {
            return;
        };
        self.close_tab(index, true, window, cx);
        self.focus_active_tab(window, cx);
    }

    /// Every tab's note to the disk, for the exits that owe more than the note on
    /// screen: `:q`, `:wq`, a termination signal, and the window manager's close.
    /// Whether every tab came out clean, which is what lets a quit decide whether it
    /// may happen.
    pub(super) fn write_all_tabs(&mut self, cx: &mut Context<Self>) -> bool {
        let mut clean = true;
        // Every pane, not just the active one (roadmap P3.2): an exit owes every
        // note on every tab bar. `write_tab` works on the active pane, so the
        // sweep walks the panes by making each one active in turn; nothing is
        // drawn or focused during the walk.
        let panes = self.panes.len();
        for pix in 0..panes {
            self.active_pane = pix;
            for index in 0..self.pane().tabs.len() {
                if !self.pane().tabs[index]
                    .editor()
                    .is_some_and(|editor| editor.read_with(cx, |editor, _cx| editor.is_dirty()))
                {
                    continue;
                }
                self.write_tab(index, cx);
                if self.pane().tabs[index]
                    .editor()
                    .is_some_and(|editor| editor.read_with(cx, |editor, _cx| editor.is_dirty()))
                {
                    clean = false;
                }
            }
        }
        clean
    }

    /// The first note this window holds that is ahead of its file, named the way the
    /// status bar names it. What `:q` and `:qall` refuse with: a refusal that says
    /// "unsaved edits" without saying *which* note leaves the user guessing, and with
    /// tabs open there can be several.
    pub(crate) fn first_dirty_note(&self, cx: &gpui::App) -> Option<String> {
        (0..self.panes.len()).find_map(|pane| self.first_dirty_note_in_pane(pane, cx))
    }

    /// The same question about one pane, which is what `:q` asks when it is about to
    /// close that pane and nothing else.
    pub(crate) fn first_dirty_note_in_pane(&self, pane: usize, cx: &gpui::App) -> Option<String> {
        self.panes
            .get(pane)?
            .tabs
            .iter()
            .find_map(|tab| Self::dirty_note(tab, cx))
    }

    /// The same question about one tab.
    pub(crate) fn dirty_note_in_tab(&self, tab: usize, cx: &gpui::App) -> Option<String> {
        self.pane()
            .tabs
            .get(tab)
            .and_then(|tab| Self::dirty_note(tab, cx))
    }

    /// How many tabs hold a note ahead of its file: what `:wall` reports, so a write
    /// that did four things says it did four and one that did nothing says that.
    pub(crate) fn dirty_tab_count(&self, cx: &gpui::App) -> usize {
        self.panes
            .iter()
            .flat_map(|pane| pane.tabs.iter())
            .filter(|tab| Self::dirty_note(tab, cx).is_some())
            .count()
    }

    /// A tab's note, named, when the tab is ahead of its file. A graph tab has no
    /// path and no editor, so it is never the answer.
    fn dirty_note(tab: &Tab, cx: &gpui::App) -> Option<String> {
        let dirty = tab
            .editor()
            .is_some_and(|editor| editor.read_with(cx, |editor, _cx| editor.is_dirty()));
        dirty.then(|| tab.path()).flatten().map(rel_text)
    }

    /// The tabs as the tab bar and the session file want them: whether the tab is the
    /// graph, its path, whether the note is ahead of the disk, and the view the tab is
    /// in. A graph tab has no path, no dirty state and no view, which is what the tab
    /// bar and the session both read as "this one is the graph".
    pub(crate) fn tab_state(&self, cx: &gpui::App) -> Vec<TabState> {
        self.pane().tab_state(cx)
    }
}

impl Pane {
    pub(crate) fn tab_state(&self, cx: &gpui::App) -> Vec<TabState> {
        self.tabs
            .iter()
            .map(|tab| TabState {
                id: tab.id,
                pinned: tab.pinned,
                graph: tab.is_graph(),
                path: tab.path().map(|path| path.to_path_buf()),
                dirty: tab
                    .editor()
                    .is_some_and(|editor| editor.read_with(cx, |editor, _cx| editor.is_dirty())),
                view: tab
                    .editor()
                    .map(|editor| editor.read(cx).view().word().to_string())
                    .unwrap_or_default(),
                // Only the graph tab has a camera, and only once it has been painted
                // at least once: before that there is nothing to remember.
                camera: match &tab.content {
                    TabContent::Graph(view) => {
                        view.read(cx)
                            .camera()
                            .map(|camera| shale_core::session::GraphSeat {
                                pan: camera.pan,
                                zoom: camera.zoom,
                            })
                    }
                    TabContent::Note { .. } => None,
                },
                // The graph's space, and — in the projected one — only the angle it was
                // turned to. The framing is left out on purpose: see the seat's own note
                // in core (roadmap P3.6).
                mode: match &tab.content {
                    TabContent::Graph(view) => Some(match view.read(cx).mode() {
                        crate::graph::Dim::Two => "2d".to_string(),
                        crate::graph::Dim::Three => "3d".to_string(),
                    }),
                    TabContent::Note { .. } => None,
                },
                orientation: match &tab.content {
                    TabContent::Graph(view) => {
                        view.read(cx)
                            .camera3()
                            .map(|camera| shale_core::session::Orientation {
                                yaw: camera.yaw,
                                pitch: camera.pitch,
                            })
                    }
                    TabContent::Note { .. } => None,
                },
            })
            .collect()
    }
}

/// What a tab looks like from outside it: enough for the tab bar to draw a row and
/// for the session file to remember one.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct TabState {
    /// The tab's stable id, which is what a click is answered with.
    pub(crate) id: usize,
    /// The note it holds, or `None` for an empty tab and for the graph.
    pub(crate) path: Option<PathBuf>,
    /// Whether this tab is the vault's graph rather than a note.
    pub(crate) graph: bool,
    /// Where the graph tab was looking, for the session file. `None` for a note tab.
    pub(crate) camera: Option<shale_core::session::GraphSeat>,
    /// Which space the graph tab was in, `"2d"` or `"3d"`. `None` for a note tab.
    pub(crate) mode: Option<String>,
    /// The angle the projected view was turned to. `None` for a note tab, and for a
    /// flat graph that has never been rotated.
    pub(crate) orientation: Option<shale_core::session::Orientation>,
    /// Whether its note is ahead of the disk: the dot on the tab.
    pub(crate) dirty: bool,
    /// Whether the user pinned it: the mark on the tab, and the reason a jump will
    /// open a new tab rather than read over this one.
    pub(crate) pinned: bool,
    /// Which of the three views the tab is in, since a tab keeps its own.
    pub(crate) view: String,
}
