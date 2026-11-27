//! The GM toolkit's doors (roadmap P7.4).
//!
//! Two commands and no new surface. The GM screen is a note — the one that declares
//! `type: gm-screen` — opened pinned in a side pane, its `![[query]]` embeds already
//! refreshing with the vault because that is how embeds work (P4.0). The session
//! spine is a naming convention over the props index — `:session <n>` opens or starts
//! the note, and the story-so-far and the party ledger are saved `.shq` files the GM
//! writes, not code here. The rulings put the vocabulary in the vault; these doors
//! only walk to it.
//!
//! The screen's pane rules, shipped on the ruling of record (brainstorm "GM screen"):
//!
//! - **The screen is read, not typed in.** The split opens to the right and the
//!   keyboard stays in the note the reader was in — the opposite of `ctrl-w v`,
//!   which follows the split because a split-with-no-purpose is an editing move and
//!   this one is not.
//! - **The screen's tab is pinned.** A jump out of the note in hand must not read
//!   the screen away (P4.13a's "do not replace me" is exactly the promise a
//!   reference pane needs).
//! - **Already open is found, not duplicated.** The window's find rule
//!   ([`Workspace::open_note`]) answers when a tab already holds the screen; the
//!   split only happens when none does.

use gpui::{Context, Window};
use shale_core::gm;
use shale_core::vault::rel_text;
use std::path::PathBuf;

use crate::acts::{GmScreen, SessionLatest};

use super::Workspace;
use super::notes::Load;
use super::panes::SplitDir;

impl Workspace {
    /// `:gm-screen` and the palette's **Open the GM screen in a side pane**: find
    /// the screen note (starting one when the vault has none), and put it in a
    /// pinned tab in a new pane to the right — or focus the tab that already holds
    /// it.
    pub(super) fn gm_screen(&mut self, _: &GmScreen, window: &mut Window, cx: &mut Context<Self>) {
        let screen = match gm::screen_note(&self.vault) {
            Some(path) => path,
            None => match self.create_screen_note(cx) {
                Some(path) => path,
                // The refusal is already said, in the voice of the write that failed.
                None => return,
            },
        };
        if let Some((pix, tix)) = self.tab_for_path_anywhere(&screen) {
            // The find rule does the moving: a screen another pane holds comes to
            // the pane with the keyboard, whole.
            self.open_note(&screen, cx);
            let _ = (pix, tix);
            return;
        }
        // Split the pane in hand to the right. `split_pane` hands the keyboard to
        // the new pane; the screen pane is a reference, so the keyboard goes back
        // where the reader was.
        let reading = self.active_pane;
        self.split_pane(SplitDir::Row, false, window, cx);
        let screen_pane = self.active_pane;
        // `load_note` with `Here`, not `open_note`: the find rule would answer the
        // empty new pane's tab as if the screen were somewhere else to be found —
        // the same reasoning as the split-with-buffer path in `split_pane`.
        self.load_note(&screen, Load::Here, cx);
        let active = self.panes[screen_pane].active;
        self.panes[screen_pane].tabs[active].pinned = true;
        self.active_pane = reading;
        self.focus_active_tab(window, cx);
        self.say(format!("opened {} in a side pane", rel_text(&screen)), cx);
        cx.notify();
    }

    /// The screen note the vault does not have yet: the file is made, and the
    /// starter body declares `type: gm-screen` and shows the embed pattern, so the
    /// first `:gm-screen` teaches its own next step.
    fn create_screen_note(&mut self, cx: &mut Context<Self>) -> Option<PathBuf> {
        let created = match self.vault.create_note(gm::SCREEN_NAME) {
            Ok(rel) => rel,
            Err(err) => {
                self.say(format!("{err:#}"), cx);
                return None;
            }
        };
        let campaign = self.config.gm.campaign.clone();
        if let Err(err) = self
            .vault
            .write(&created, &gm::screen_body(Some(&campaign)))
        {
            self.say(format!("{err:#}"), cx);
            return None;
        }
        self.refresh_entries(cx);
        self.index_created(&created);
        self.refresh_link_names(cx);
        self.tree_selection = Some(created.clone());
        Some(created)
    }

    /// The palette row and bare `:session`: tonight's session note, which is the
    /// highest-numbered one the folder holds.
    pub(super) fn session_latest(
        &mut self,
        _: &SessionLatest,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.session_command(None, cx);
    }

    /// `:session [n]` (roadmap P7.4, the session-spine ruling): open session `n`,
    /// creating it with its spine props when the folder does not have it. A bare
    /// `:session` asks the folder for its highest number — highest, not newest,
    /// because a backfilled `Session 3` must not become tonight.
    pub(crate) fn session_command(&mut self, n: Option<u32>, cx: &mut Context<Self>) {
        let folder = PathBuf::from(&self.config.gm.session_folder);
        let n = match n {
            Some(n) => n,
            None => match gm::latest_session(&self.vault, &folder) {
                Some(n) => n,
                None => {
                    self.say(
                        format!(
                            "no session notes in {} yet — `:session 1` starts one",
                            rel_text(&folder)
                        ),
                        cx,
                    );
                    return;
                }
            },
        };
        let path = folder.join(format!("{}.md", gm::session_name(n)));
        if !self.vault.exists(&path) {
            // `create_note` makes the folders and refuses a name already taken;
            // the spine body then replaces the bare heading it starts with. A
            // folder name the vault cannot write is refused here, in the voice of
            // the write, rather than repaired at the door.
            let created = match self.vault.create_note(&path) {
                Ok(rel) => rel,
                Err(err) => {
                    self.say(format!("{err:#}"), cx);
                    return;
                }
            };
            let campaign = self.config.gm.campaign.clone();
            if let Err(err) = self
                .vault
                .write(&created, &gm::session_body(Some(&campaign), n))
            {
                self.say(format!("{err:#}"), cx);
                return;
            }
            self.refresh_entries(cx);
            self.index_created(&created);
            self.refresh_link_names(cx);
            self.say(format!("created {}", rel_text(&created)), cx);
        }
        self.open_note(&path, cx);
    }
}
