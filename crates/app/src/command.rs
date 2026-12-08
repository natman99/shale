//! The command registry: one table of every command the app can run.
//!
//! Before this, the command palette (`workspace::commands`) and the `:` command
//! line (`ex`) each carried their own idea of the command set, and nothing
//! checked they agreed. This module is the one source of truth: every command
//! has a stable **id**, a human **label**, the **keys** that reach it, the **ex**
//! words that spell it, how its **argument** is spelled, and the gpui **action**
//! that runs it. The palette and the command line are two front-ends over the
//! same rows, so a command cannot be renamed in one and missed in the other, and
//! the generated docs (roadmap P2.2) and the MCP surface (P2.3) read the ids from
//! here rather than each keeping a third copy.
//!
//! ## Why the action is the handler
//!
//! The keymap already names an action per command, and the palette dispatches
//! that action — which is what keeps the palette honest to the keys. The command
//! line now dispatches the *same* action for every command that takes no
//! argument, so `:w`, `ctrl-s`, and the palette row all reach one handler through
//! one id. The commands that carry an argument (`:theme gruvbox`,
//! `:wordcount notes/`, `:focus section`, `:wq`) keep their argument handling in
//! `ex`, because a gpui action for a no-argument command cannot carry one — but
//! they still resolve to a registry id, which is what the parity test checks.

use gpui::Action;

use crate::acts::*;

/// One command, as every front-end sees it.
///
/// `Copy` so a palette row can hold one by value: every field is a static
/// reference, a bool, or a function pointer.
#[derive(Clone, Copy)]
pub(crate) struct Command {
    /// The stable id. Dotted `area.verb` so it reads in the docs and the MCP
    /// surface, and so renaming the label never changes what an agent calls.
    id: &'static str,
    /// The palette row's text, and the docs' name for it.
    label: &'static str,
    /// The keys that reach it, shown after the label in the palette. A command with
    /// several ways in lists them all, and says so when one only works in the file
    /// tree. Empty when the command line is the only way in — the `:` spelling comes
    /// from [`Command::ex`], and [`Command::hint`] puts the two together, because a
    /// command written out in both places is a command that can disagree with itself.
    keys: &'static str,
    /// The full command-line invocations that spell this command, first
    /// canonical. Empty for a command `:` cannot reach. The parity test feeds
    /// each through [`crate::ex::parse`] and checks it resolves back to this id.
    ex: &'static [&'static str],
    /// How the command's argument is spelled, for the docs and the palette hint.
    /// Empty when the command takes none.
    args: &'static str,
    /// Whether the palette lists it. Every command is in the docs; a command line
    /// composite like `:wq` is real but has no palette row.
    in_palette: bool,
    /// The action that runs the no-argument form. `None` only for a command-line
    /// composite that is not one action (`:wq`); the palette never lists those.
    action: Option<fn() -> Box<dyn Action>>,
}

impl Command {
    /// The palette's rows, in the order it lists them before anything is typed.
    pub(crate) fn all() -> impl Iterator<Item = Command> {
        ALL.iter().copied().filter(|command| command.in_palette)
    }

    /// Every command, palette-listed or not — what the docs and the MCP surface
    /// enumerate.
    ///
    /// `allow(dead_code)`: the running app only ever needs the palette's rows. The
    /// generated docs (roadmap P2.2) and the MCP resources (P2.3) are the consumers
    /// of the whole table, and this is where they read it from.
    #[allow(dead_code)]
    pub(crate) fn every() -> &'static [Command] {
        ALL
    }

    pub(crate) fn id(self) -> &'static str {
        self.id
    }

    pub(crate) fn label(self) -> &'static str {
        self.label
    }

    /// The keys, exactly as the table spells them — empty when the command line is
    /// the only way in. The palette searches these along with the label; for what it
    /// shows after the label, use [`Command::hint`].
    pub(crate) fn keys(self) -> &'static str {
        self.keys
    }

    /// The command-line words that spell this command, each one a whole
    /// invocation. The docs table lists them all. `allow(dead_code)`: the palette
    /// shows only the first (through [`Command::hint`]) and deliberately does not
    /// search them, so only the docs and the MCP surface read the whole list.
    #[allow(dead_code)]
    pub(crate) fn ex(self) -> &'static [&'static str] {
        self.ex
    }

    /// How the command's argument is spelled. `allow(dead_code)`: the command line
    /// is what parses arguments, and it does so in `ex`; this is for the docs and
    /// the MCP surface, which have to tell an agent what to type.
    #[allow(dead_code)]
    pub(crate) fn args(self) -> &'static str {
        self.args
    }

    /// The action to dispatch at whatever has the keyboard. Only ever called for
    /// a command that has one: the palette's rows and the command line's
    /// no-argument commands, never a composite.
    pub(crate) fn action(self) -> Box<dyn Action> {
        (self
            .action
            .expect("a palette or no-argument command always has an action"))()
    }

    /// The name gpui gives the action that runs this command, for the keymap's docs
    /// to join a binding to the command it reaches. `None` for a command-line
    /// composite that is not one action (`:wq`).
    pub(crate) fn action_name(self) -> Option<&'static str> {
        self.action.map(|make| make().name())
    }

    /// The command an id names, if any. The command line and (roadmap P2.3) the
    /// MCP surface look commands up this way.
    pub(crate) fn by_id(id: &str) -> Option<Command> {
        ALL.iter().copied().find(|command| command.id == id)
    }

    /// What the palette shows after the label: the keys, then how the command line
    /// spells the same command. Derived from the two fields rather than written out
    /// in both, so a command cannot say one thing in the palette and another in the
    /// docs.
    pub(crate) fn hint(self) -> String {
        let mut parts = Vec::new();
        if !self.keys.is_empty() {
            parts.push(self.keys.to_string());
        }
        if let Some(word) = self.ex.first() {
            let mut line = word.to_string();
            if !self.args.is_empty() {
                line.push(' ');
                line.push_str(self.args);
            }
            parts.push(format!(":{line}"));
        }
        parts.join(", ")
    }

    /// The command-line spellings, each with the argument it takes: what the docs'
    /// table lists, and what an agent has to type.
    #[allow(dead_code)]
    pub(crate) fn ex_lines(self) -> Vec<String> {
        self.ex
            .iter()
            .map(|word| {
                if self.args.is_empty() {
                    format!(":{word}")
                } else {
                    format!(":{word} {}", self.args)
                }
            })
            .collect()
    }

    /// The repo's command reference (`docs/commands.md`), rendered from the table.
    ///
    /// Generated, and checked by `the_docs_are_the_registry`, which rewrites the
    /// file instead of asserting when `SHALE_UPDATE_DOCS=1` is set. The file is the
    /// artifact roadmap P2.3 serves as an MCP resource, so the app's table and what
    /// an agent reads are the same text. `allow(dead_code)`: the running app does
    /// not render docs; `:help` (the same pipeline, later) will.
    #[allow(dead_code)]
    pub(crate) fn docs() -> String {
        let dash = |text: &str| {
            if text.is_empty() {
                "—".to_string()
            } else {
                format!("`{text}`")
            }
        };
        let mut out = String::from(
            "# Shale's commands\n\
             \n\
             Generated from the table in `crates/app/src/command.rs` — do not edit by hand. A\n\
             test fails when this file and the table disagree; `SHALE_UPDATE_DOCS=1 cargo test\n\
             -p shale-app` rewrites it.\n\
             \n\
             Every command has a stable **id**: what the docs, the MCP surface and any later\n\
             macro language name it by, so renaming a label never breaks a caller. **Keys** are\n\
             what to press, and a key that only works in the file tree says so. **Command line**\n\
             is what to type after `:` in normal mode. **Args** is how the argument is spelled,\n\
             as you would type it.\n\
             \n\
             | id | what it does | keys | command line | args |\n\
             | --- | --- | --- | --- | --- |\n",
        );
        for command in ALL {
            let lines = command.ex_lines();
            out.push_str(&format!(
                "| `{}` | {} | {} | {} | {} |\n",
                command.id,
                command.label,
                dash(command.keys),
                if lines.is_empty() {
                    "—".to_string()
                } else {
                    lines
                        .iter()
                        .map(|line| format!("`{line}`"))
                        .collect::<Vec<_>>()
                        .join(", ")
                },
                dash(command.args),
            ));
        }
        let hidden: Vec<String> = ALL
            .iter()
            .filter(|command| !command.in_palette)
            .map(|command| format!("`{}`", command.id))
            .collect();
        out.push_str(&format!(
            "\n\
             The palette does not list {}: `tab.close-force` and `tab.write-close` are the\n\
             two halves of a promise (`:q!`, `:wq`) rather than rows to browse,\n\
             `app.quit-force` and `app.write-quit` are the exit that throws unsaved edits\n\
             away and the one that keeps them (not a row to offer next to *Quit Shale* in\n\
             a list you pick from), and the `review.*` keys other than `review.focus` mean\n\
             nothing while the review view is off screen — which is only when nothing is\n\
             waiting.\n",
            hidden.join(", "),
        ));
        out
    }
}

/// The whole command set. The palette order is the order these appear in, so the
/// rows a user sees before typing are the first `in_palette` entries here.
const ALL: &[Command] = &[
    Command {
        id: "note.save",
        label: "Save the note",
        keys: "ctrl-s",
        ex: &["w", "write"],
        // The argument only applies to a note that has no name yet; on a named
        // note `:w` writes and refuses to rename (`:rename` does that, links and
        // all). An unnamed note with no argument names itself after its first line.
        args: "[name]",
        in_palette: true,
        action: Some(|| Box::new(Save)),
    },
    // `:q` closes the tab it was typed in — vim's shape, and the one the user's hand
    // already knows. The cascade (pane, then window, then the run) is in the handler;
    // the table's job is to say what the word asks for.
    Command {
        id: "tab.close",
        label: "Close this tab",
        keys: "",
        ex: &["q", "quit"],
        args: "",
        in_palette: true,
        action: Some(|| Box::new(CloseTab)),
    },
    // The bang version: the same close without the write. Not in the palette — a list
    // you choose from should not offer "throw the work away" next to "Close this tab" —
    // so the command line is the only way in, and the bang the user types is what
    // says they meant it.
    Command {
        id: "tab.close-force",
        label: "Close this tab, discarding unsaved edits",
        keys: "",
        ex: &["q!", "quit!"],
        args: "",
        in_palette: false,
        action: Some(|| Box::new(CloseTabForce)),
    },
    // A command-line composite, not one action, and no palette row: it is here so
    // the docs list it and the parity test covers `:wq`.
    Command {
        id: "tab.write-close",
        label: "Save, then close this tab",
        keys: "",
        ex: &["wq", "x", "xit", "exit"],
        args: "",
        in_palette: false,
        action: None,
    },
    // Leaving the building has its own words now. `ctrl-q` keeps its meaning: the key
    // was always "end this run", never "lose this tab".
    Command {
        id: "app.quit",
        label: "Quit Shale",
        keys: "ctrl-q",
        ex: &["qall", "qa"],
        args: "",
        in_palette: true,
        action: Some(|| Box::new(Quit)),
    },
    Command {
        id: "app.quit-force",
        label: "Quit Shale, discarding unsaved edits",
        keys: "",
        ex: &["qall!", "qa!"],
        args: "",
        in_palette: false,
        action: Some(|| Box::new(QuitForce)),
    },
    Command {
        id: "note.write-all",
        label: "Save every dirty note",
        keys: "",
        ex: &["wall", "wa"],
        args: "",
        in_palette: true,
        action: Some(|| Box::new(WriteAll)),
    },
    // Also a composite: the write is unconditional and the exit depends on it.
    Command {
        id: "app.write-quit",
        label: "Save every note, then quit Shale",
        keys: "",
        ex: &["wqall", "wqa"],
        args: "",
        in_palette: false,
        action: None,
    },
    Command {
        id: "note.new",
        label: "New note",
        keys: "ctrl-n, n in the tree",
        ex: &[],
        args: "",
        in_palette: true,
        action: Some(|| Box::new(NewNote)),
    },
    Command {
        id: "folder.new",
        label: "New folder",
        keys: "ctrl-shift-n, shift-n in the tree",
        ex: &[],
        args: "",
        in_palette: true,
        action: Some(|| Box::new(NewFolder)),
    },
    Command {
        id: "note.add-properties",
        label: "Add frontmatter properties to the note",
        keys: "",
        ex: &[],
        args: "",
        in_palette: true,
        action: Some(|| Box::new(AddProperties)),
    },
    Command {
        id: "note.rename",
        label: "Rename the selected note",
        keys: "ctrl-shift-r, r in the tree",
        ex: &[],
        args: "",
        in_palette: true,
        action: Some(|| Box::new(RenameNote)),
    },
    Command {
        id: "graph.lens",
        label: "Choose a lens for the graph",
        keys: "",
        ex: &["lens", "lens save"],
        args: "[name]",
        in_palette: true,
        action: Some(|| Box::new(GraphLens)),
    },
    Command {
        id: "note.move",
        label: "Move the selected note to another folder",
        keys: "ctrl-shift-m, m in the tree",
        ex: &["move"],
        args: "[folder]",
        in_palette: true,
        action: Some(|| Box::new(MoveNote)),
    },
    Command {
        id: "note.delete",
        label: "Delete the selected note",
        keys: "ctrl-shift-d, shift-d in the tree",
        ex: &[],
        args: "",
        in_palette: true,
        action: Some(|| Box::new(DeleteNote)),
    },
    // The trash (roadmap P4.10). A delete is no longer the end: the note goes to
    // `.shale/trash/` under the path it had, and these are the four doors back.
    Command {
        id: "trash.show",
        label: "Show the vault's trash",
        keys: "",
        ex: &["trash"],
        args: "",
        in_palette: true,
        action: Some(|| Box::new(TrashShow)),
    },
    Command {
        id: "trash.restore",
        label: "Restore a note from the trash",
        keys: "enter in the trash view",
        ex: &["trash restore"],
        args: "[name]",
        in_palette: true,
        action: Some(|| Box::new(TrashRestore)),
    },
    Command {
        id: "trash.purge",
        label: "Purge a note from the trash",
        keys: "shift-d in the trash view",
        ex: &["trash purge"],
        args: "[name]",
        in_palette: true,
        action: Some(|| Box::new(TrashPurge)),
    },
    Command {
        id: "trash.empty",
        label: "Empty the trash",
        keys: "",
        ex: &["trash empty"],
        args: "",
        in_palette: true,
        action: Some(|| Box::new(TrashEmpty)),
    },
    Command {
        id: "note.open",
        label: "Open a note",
        keys: "space f, g f",
        ex: &["e", "edit", "open"],
        args: "",
        in_palette: true,
        action: Some(|| Box::new(QuickOpen)),
    },
    Command {
        id: "jump.back",
        label: "Jump back to the previous note",
        keys: "ctrl-o",
        ex: &[],
        args: "",
        in_palette: true,
        action: Some(|| Box::new(JumpBack)),
    },
    Command {
        id: "jump.forward",
        label: "Jump forward to the next note",
        keys: "ctrl-i",
        ex: &[],
        args: "",
        in_palette: true,
        action: Some(|| Box::new(JumpForward)),
    },
    Command {
        id: "vault.search",
        label: "Search the vault",
        keys: "ctrl-shift-f, space s",
        ex: &[],
        args: "",
        in_palette: true,
        action: Some(|| Box::new(SearchVault)),
    },
    Command {
        id: "theme.change",
        label: "Change the theme",
        keys: "",
        // Bare `:theme` opens the picker; `:theme <name>` is the argument form,
        // spelled by the `args` field and handled in `ex`.
        ex: &["theme"],
        args: "[name]",
        in_palette: true,
        action: Some(|| Box::new(ChangeTheme)),
    },
    Command {
        id: "vault.switch",
        label: "Switch vault",
        keys: "",
        ex: &["vault"],
        args: "",
        in_palette: true,
        action: Some(|| Box::new(ChangeVault)),
    },
    Command {
        id: "window.new",
        label: "New window on this vault",
        keys: "",
        ex: &["new-window"],
        args: "",
        in_palette: true,
        action: Some(|| Box::new(NewWindow)),
    },
    Command {
        id: "theme.export",
        label: "Save the palette to a theme file",
        keys: "",
        // The command line only: it needs a name for the new file, so there is
        // nothing for a palette row or a key to mean.
        ex: &["theme export"],
        args: "<name>",
        in_palette: false,
        action: None,
    },
    Command {
        id: "checker.on",
        label: "Turn the spellchecker on",
        keys: "",
        ex: &["harper on", "harper 1", "spellcheck on", "spell on"],
        args: "",
        in_palette: true,
        action: Some(|| Box::new(CheckerOn)),
    },
    Command {
        id: "checker.off",
        label: "Turn the spellchecker off",
        keys: "",
        ex: &["harper off", "harper 0", "spellcheck off", "spell off"],
        args: "",
        in_palette: true,
        action: Some(|| Box::new(CheckerOff)),
    },
    Command {
        id: "checker.show",
        label: "Show the checker's note for this word",
        keys: "K",
        ex: &[],
        args: "",
        in_palette: true,
        action: Some(|| Box::new(ShowNote)),
    },
    Command {
        id: "view.raw",
        label: "Show the note as source",
        keys: "space r",
        ex: &["raw", "source", "src"],
        args: "",
        in_palette: true,
        action: Some(|| Box::new(ViewRaw)),
    },
    Command {
        id: "view.live",
        label: "Show the note as live preview",
        keys: "space l",
        ex: &["live"],
        args: "",
        in_palette: true,
        action: Some(|| Box::new(ViewLive)),
    },
    Command {
        id: "view.preview",
        label: "Show the note as read-only preview",
        keys: "space p",
        ex: &["preview", "view"],
        args: "",
        in_palette: true,
        action: Some(|| Box::new(ViewPreview)),
    },
    Command {
        id: "focus.toggle",
        label: "Dim everything but this block",
        keys: "space d",
        // Bare `:focus` is the toggle the action runs; `on|off` and the scope
        // words are argument forms handled in `ex`, spelled here for the docs.
        ex: &["focus", "dim"],
        args: "[on|off|block|section]",
        in_palette: true,
        action: Some(|| Box::new(ToggleFocus)),
    },
    Command {
        id: "typewriter.toggle",
        label: "Centre the view on the caret",
        keys: "",
        ex: &["typewriter"],
        args: "[on|off]",
        in_palette: true,
        action: Some(|| Box::new(ToggleTypewriter)),
    },
    Command {
        id: "tree.toggle",
        label: "Show or hide the file tree",
        keys: "space e",
        // The bare form is the toggle the action runs; `on|off` is spelled for the
        // docs and answered in `ex`, the same way `:focus` is.
        ex: &["tree"],
        args: "[on|off]",
        in_palette: true,
        action: Some(|| Box::new(TreeToggle)),
    },
    Command {
        id: "sidebar.toggle",
        label: "Show or hide the sidebar",
        keys: "space b",
        // The bare form is the toggle; `on|off` and a view word (`:sidebar outline`) are
        // answered in the ex parser.
        ex: &["sidebar"],
        args: "[on|off|<view>]",
        in_palette: true,
        action: Some(|| Box::new(SidebarToggle)),
    },
    Command {
        id: "sidebar.focus",
        label: "Focus the sidebar",
        keys: "ctrl-w l",
        ex: &[],
        args: "",
        in_palette: true,
        action: Some(|| Box::new(FocusSidebar)),
    },
    Command {
        id: "window.left",
        label: "Focus the file tree",
        keys: "ctrl-w h",
        ex: &[],
        args: "",
        in_palette: true,
        action: Some(|| Box::new(WindowLeft)),
    },
    Command {
        id: "window.right",
        // The pane on the right, when there is one; the tab already on screen, when
        // there is not. It used to say "Focus the note", which was true of the common
        // case and a promise the graph tab did not keep: the graph is a tab like any
        // other, and `ctrl-w l` is not a door out of it.
        label: "Focus the pane to the right",
        keys: "ctrl-w l",
        ex: &[],
        args: "",
        in_palette: true,
        action: Some(|| Box::new(WindowRight)),
    },
    Command {
        id: "note.undo",
        label: "Undo",
        keys: "u, ctrl-z",
        ex: &[],
        args: "",
        in_palette: true,
        action: Some(|| Box::new(Undo)),
    },
    Command {
        id: "note.redo",
        label: "Redo",
        keys: "ctrl-r, ctrl-y, ctrl-shift-z",
        ex: &[],
        args: "",
        in_palette: true,
        action: Some(|| Box::new(Redo)),
    },
    // The one outward copy. A plain `y` needs no command at all — the editor mirrors
    // its register to the system clipboard — so this is the copy that can take a
    // *selection*, and the one that says out loud what went. The key, the leader
    // chord and the four `:` words are one command, one handler, one id.
    Command {
        id: "clipboard.copy",
        label: "Copy to clipboard",
        keys: "ctrl-shift-c, space y",
        ex: &["y", "yank", "clip", "copy"],
        args: "",
        in_palette: true,
        action: Some(|| Box::new(CopyText)),
    },
    Command {
        id: "clipboard.paste",
        label: "Paste text or an attachment",
        keys: "ctrl-shift-v",
        ex: &["paste", "p"],
        args: "",
        in_palette: true,
        action: Some(|| Box::new(PasteText)),
    },
    Command {
        id: "vault.props",
        label: "Show this note's properties",
        keys: "",
        ex: &["props", "properties"],
        args: "",
        in_palette: true,
        action: Some(|| Box::new(Props)),
    },
    Command {
        id: "vault.keys",
        label: "List the vault's property keys",
        keys: "",
        ex: &["keys"],
        args: "",
        in_palette: true,
        action: Some(|| Box::new(PropertyKeys)),
    },
    Command {
        id: "vault.sections",
        label: "Jump to a section",
        keys: "",
        ex: &["sections"],
        args: "[pattern]",
        in_palette: true,
        action: Some(|| Box::new(Sections)),
    },
    Command {
        id: "vault.blocks",
        // The label carries the word the command is named by *and* the noun it takes,
        // so `:blocks` typed into the palette reaches it — "Jump to a block" is
        // unreachable from `blocks`, which is how the first version of this test failed.
        label: "Jump to a block by its id",
        keys: "",
        ex: &["blocks"],
        args: "[pattern]",
        in_palette: true,
        action: Some(|| Box::new(Blocks)),
    },
    Command {
        id: "note.block-id",
        label: "Give the block under the caret an id",
        keys: "",
        ex: &["block-id"],
        args: "[id]",
        in_palette: true,
        action: Some(|| Box::new(AddBlockId)),
    },
    Command {
        id: "vault.query",
        label: "Run a saved query",
        keys: "",
        ex: &["query"],
        args: "",
        in_palette: true,
        action: Some(|| Box::new(RunQuery)),
    },
    Command {
        id: "vault.save-query",
        label: "Save a search as a query",
        keys: "",
        ex: &["save-query"],
        args: "[search]",
        in_palette: true,
        action: Some(|| Box::new(SaveQuery)),
    },
    Command {
        id: "vault.rename-key",
        label: "Rename a property key across the vault",
        keys: "",
        ex: &["rename-key"],
        args: "[old] [new]",
        in_palette: true,
        action: Some(|| Box::new(RenamePropertyKey)),
    },
    Command {
        id: "vault.wordcount",
        label: "Count the vault's words",
        keys: "",
        ex: &["wordcount", "wc"],
        args: "[folder]",
        in_palette: true,
        action: Some(|| Box::new(WordCount)),
    },
    // ---- agent edit review (roadmap P2.5a) --------------------------------
    // The strip only exists while the queue is non-empty, so only the way *in* is a
    // palette row: the rest mean nothing with nothing waiting, and a palette full of
    // rows that would each answer "nothing to accept" is noise. They are still
    // registry commands, because the keys, the docs and the MCP surface all read this
    // one table, and a command that is not here is a command no door can name.
    Command {
        id: "review.focus",
        label: "Review the pending hunks",
        keys: "",
        ex: &["review", "pending"],
        args: "",
        in_palette: true,
        action: Some(|| Box::new(ReviewFocus)),
    },
    Command {
        id: "review.next",
        label: "Next pending hunk",
        keys: "j in the sidebar, ]a in the note",
        ex: &[],
        args: "",
        in_palette: false,
        action: Some(|| Box::new(ReviewNext)),
    },
    Command {
        id: "review.prev",
        label: "Previous pending hunk",
        keys: "k in the sidebar, [a in the note",
        ex: &[],
        args: "",
        in_palette: false,
        action: Some(|| Box::new(ReviewPrev)),
    },
    Command {
        id: "review.accept",
        label: "Accept the pending hunk under the marker",
        keys: "y in the sidebar",
        ex: &[],
        args: "",
        in_palette: false,
        action: Some(|| Box::new(ReviewAccept)),
    },
    Command {
        id: "review.reject",
        label: "Reject the pending hunk under the marker",
        keys: "x in the sidebar",
        ex: &[],
        args: "",
        in_palette: false,
        action: Some(|| Box::new(ReviewReject)),
    },
    Command {
        id: "review.open-note",
        label: "Open the note the pending hunk is about",
        keys: "o in the sidebar",
        ex: &[],
        args: "",
        in_palette: false,
        action: Some(|| Box::new(ReviewOpenNote)),
    },
    Command {
        id: "review.collapse",
        label: "Collapse or expand the pending hunk under the marker",
        keys: "za in the sidebar",
        ex: &[],
        args: "",
        in_palette: false,
        action: Some(|| Box::new(ReviewCollapse)),
    },
    // ---- tabs (roadmap P3.1) -----------------------------------------------
    // The tab bar answers to the pointer, `g t`/`g T` answer in the note, and the
    // command line has vim's spellings. Only the ways to get a tab and lose one are
    // palette rows: `tab.next`/`tab.prev`/`tab.only` are things the user is already
    // doing with a key or a word, and a palette row for each would be noise.
    // `ctrl-t` makes a blank tab (ruled 2026-11-27); the duplicate-the-note job stays
    // on the command line's vim spellings, which is where a reader looking for it
    // already is.
    Command {
        id: "tab.blank",
        label: "New blank tab",
        keys: "ctrl-t",
        ex: &[],
        args: "",
        in_palette: true,
        action: Some(|| Box::new(TabBlank)),
    },
    Command {
        id: "tab.new",
        label: "Open this note in a new tab",
        keys: "",
        ex: &["tabnew", "tabedit"],
        args: "",
        in_palette: true,
        action: Some(|| Box::new(TabNew)),
    },
    Command {
        id: "tab.next",
        label: "Next tab",
        keys: "gt",
        ex: &["tabnext", "tabn"],
        args: "",
        in_palette: false,
        action: Some(|| Box::new(TabNext)),
    },
    Command {
        id: "tab.prev",
        label: "Previous tab",
        keys: "gT",
        ex: &["tabprev", "tabp"],
        args: "",
        in_palette: false,
        action: Some(|| Box::new(TabPrev)),
    },
    Command {
        id: "tab.close-write",
        label: "Close this tab, saving first",
        keys: "the tab's ×",
        ex: &["tabclose", "tabc"],
        args: "",
        in_palette: true,
        action: Some(|| Box::new(TabClose)),
    },
    Command {
        id: "tab.only",
        label: "Close every tab but this one",
        keys: "",
        ex: &["tabonly", "tabo"],
        args: "",
        in_palette: false,
        action: Some(|| Box::new(TabOnly)),
    },
    // The pin is in the palette because it is a state to look at and set, not a
    // reflex: the tab bar shows a mark for it, and a user who sees the mark should be
    // able to ask what it means from the palette.
    Command {
        id: "tab.pin",
        label: "Pin or unpin this tab",
        keys: "",
        ex: &["pin"],
        args: "",
        in_palette: true,
        action: Some(|| Box::new(PinTab)),
    },
    // ---- panes (roadmap P3.2) ----------------------------------------------
    // The split alphabet lives on the `ctrl-w` prefix; these are the command-line
    // spellings vim uses, and the palette rows for the two shapes of split, which
    // are the parts a mouse-first user would never find under the prefix.
    Command {
        id: "window.split",
        label: "Split this pane, stacked",
        keys: "ctrl-w s",
        ex: &["split", "sp"],
        args: "",
        in_palette: true,
        action: Some(|| Box::new(WindowSplitDown)),
    },
    Command {
        id: "window.vsplit",
        label: "Split this pane, side by side",
        keys: "ctrl-w v",
        ex: &["vsplit", "vs"],
        args: "",
        in_palette: true,
        action: Some(|| Box::new(WindowSplitRight)),
    },
    Command {
        id: "window.close",
        label: "Close this pane, saving first",
        keys: "ctrl-w q",
        ex: &["close", "clo"],
        args: "",
        in_palette: true,
        action: Some(|| Box::new(WindowClose)),
    },
    Command {
        id: "window.only",
        label: "Close every pane but this one",
        keys: "ctrl-w o",
        ex: &["only", "on"],
        args: "",
        in_palette: false,
        action: Some(|| Box::new(WindowOnly)),
    },
    // The one tab command with an argument, so it has no action to carry one: the
    // command line calls the window directly, the way `:theme <name>` does.
    Command {
        id: "tab.move",
        label: "Move this tab",
        keys: "",
        ex: &["tabmove"],
        args: "<n>",
        in_palette: false,
        action: None,
    },
    // ---- the graph (roadmap P3.4) ------------------------------------------
    // One tab per window, so the command means "show the graph": pressing it again
    // moves the frame to the tab that already holds it. Leaving a graph tab needs no row
    // of its own either: it is tab paging, which every tab shares.
    Command {
        id: "graph.open",
        label: "Show the vault's link graph",
        keys: "space g",
        ex: &["graph", "g"],
        args: "",
        in_palette: true,
        action: Some(|| Box::new(OpenGraph)),
    },
    // The graph's two spaces (roadmap P3.6). They are commands as well as keys because
    // a mode you can only reach with a bare digit is a mode nobody finds; the palette
    // says what the words are, and `:graph3d` is what a config or a macro wants.
    Command {
        id: "graph.flat",
        label: "Graph: flat",
        keys: "2 (graph)",
        ex: &["graph2d"],
        args: "",
        in_palette: true,
        action: Some(|| Box::new(GraphMode(crate::graph::Dim::Two))),
    },
    // The local graph (roadmap M2b): the vault narrowed to the neighbourhood of the note
    // on screen. The palette row toggles at the default depth; the depth itself is the
    // command line's and the keys' (`[` and `]`), because a palette row cannot type a
    // number and a key is the faster way to change your mind.
    Command {
        id: "graph.local",
        label: "Graph: this note's neighbourhood",
        keys: "[ ] (graph)",
        ex: &["graph-local", "loc"],
        args: "[n]",
        in_palette: true,
        action: Some(|| Box::new(GraphLocal(None))),
    },
    Command {
        id: "graph.global",
        label: "Graph: the whole vault",
        keys: "\\ (graph)",
        ex: &["graph-global"],
        args: "",
        in_palette: true,
        action: Some(|| Box::new(GraphLocal(Some(0)))),
    },
    // The GM toolkit (roadmap P7.4). The screen is found by what it declares, not
    // by a configured name, so the row says where it lands rather than which file
    // it is. The label carries "screen" for the palette and stays under the
    // palette's length budget.
    Command {
        id: "gm.screen",
        label: "Open the GM screen in a side pane",
        keys: "",
        ex: &["gm-screen"],
        args: "",
        in_palette: true,
        action: Some(|| Box::new(GmScreen)),
    },
    Command {
        id: "gm.session",
        label: "Open a session note",
        keys: "",
        ex: &["session"],
        args: "[n]",
        in_palette: true,
        action: Some(|| Box::new(SessionLatest)),
    },
    // The random draw (roadmap P7.3, `random-plan.md`). The label says what lands;
    // the argument is the operator grammar, spelled out in the docs rather than
    // crowded into the label.
    Command {
        id: "gm.random",
        label: "Draw a random note",
        keys: "",
        ex: &["random"],
        args: "[filter]",
        in_palette: true,
        action: Some(|| Box::new(RandomNote)),
    },
    Command {
        id: "gm.generate",
        label: "Generate a note from a saved query",
        keys: "",
        ex: &["generate"],
        args: "<query> [name]",
        in_palette: true,
        action: Some(|| Box::new(GenerateNote)),
    },
    Command {
        id: "insert.callout",
        label: "Insert a callout at the caret",
        keys: "",
        ex: &["callout"],
        args: "[type]",
        in_palette: true,
        action: Some(|| Box::new(CalloutInsert)),
    },
    Command {
        id: "insert.table",
        label: "Insert a table skeleton at the caret",
        keys: "",
        ex: &["table"],
        args: "[cols]",
        in_palette: true,
        action: Some(|| Box::new(TableInsert)),
    },
    Command {
        id: "dice.roll",
        label: "Roll the dice line or cell at the caret",
        keys: "",
        ex: &["roll", "reroll"],
        args: "",
        in_palette: true,
        action: Some(|| Box::new(Roll)),
    },
    // The initiative tracker (roadmap P7.1). The turn is the only pair with keys: the
    // verbs that change a number need that number, so the command line is their door,
    // and the palette rows for them are the argument-free forms.
    Command {
        id: "fight.next",
        label: "Next turn",
        keys: "]t",
        ex: &[],
        args: "",
        in_palette: true,
        action: Some(|| Box::new(TurnNext)),
    },
    Command {
        id: "fight.prev",
        label: "Previous turn",
        keys: "[t",
        ex: &[],
        args: "",
        in_palette: true,
        action: Some(|| Box::new(TurnPrev)),
    },
    Command {
        id: "fight.damage",
        label: "Damage the marked combatant",
        keys: "",
        ex: &["damage", "dmg"],
        args: "<n>",
        in_palette: false,
        action: None,
    },
    Command {
        id: "fight.heal",
        label: "Heal the marked combatant",
        keys: "",
        ex: &["heal"],
        args: "<n>",
        in_palette: false,
        action: None,
    },
    Command {
        id: "fight.condition",
        label: "Set a condition on the marked combatant",
        keys: "",
        ex: &["condition", "cond"],
        args: "<name> [n]",
        in_palette: false,
        action: None,
    },
    Command {
        id: "fight.round",
        label: "Advance the round",
        keys: "",
        ex: &["round"],
        args: "[n]",
        in_palette: true,
        action: Some(|| Box::new(RoundNext)),
    },
    Command {
        id: "fight.inspect",
        label: "Inspect the marked combatant",
        keys: "",
        ex: &["inspect"],
        args: "",
        in_palette: true,
        action: Some(|| Box::new(InspectStatblock)),
    },
    Command {
        id: "fight.sort",
        label: "Sort the rows by initiative",
        keys: "",
        ex: &["sort", "sorti"],
        args: "",
        in_palette: true,
        action: Some(|| Box::new(SortRows)),
    },
    Command {
        id: "graph.projected",
        label: "Graph: 3D",
        keys: "3 (graph)",
        ex: &["graph3d"],
        args: "",
        in_palette: true,
        action: Some(|| Box::new(GraphMode(crate::graph::Dim::Three))),
    },
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ex;

    /// The heart of P2.1: the palette and the command line dispatch the same
    /// command ids. Every `ex` word the registry lists must parse back to the
    /// command it is listed under — so the two vocabularies cannot drift apart.
    #[test]
    fn every_ex_word_resolves_to_the_command_that_lists_it() {
        for command in Command::every() {
            for word in command.ex {
                let parsed = ex::parse(word);
                assert_eq!(
                    parsed.command_id(),
                    Some(command.id),
                    "`:{word}` should dispatch {}, the command that lists it",
                    command.id
                );
            }
        }
    }

    /// The other direction: every command the command line understands belongs
    /// to the registry, so `ex` cannot grow a command the docs and MCP never see.
    #[test]
    fn every_parsed_command_has_a_registry_id() {
        // One representative line per `Ex` variant that runs something.
        let lines = [
            "w",
            "q",
            "wq",
            "e",
            "harper on",
            "harper off",
            "focus",
            "focus on",
            "focus section",
            "typewriter",
            "typewriter off",
            "theme",
            "theme gruvbox-dark",
            "raw",
            "live",
            "preview",
            "yank",
            "paste",
            "wordcount notes",
            "graph",
            // The initiative tracker (P7.1): the argument forms and the bare ones.
            "damage 14",
            "heal 8",
            "condition prone 2",
            "round",
            "round 3",
            "inspect",
        ];
        for line in lines {
            let parsed = ex::parse(line);
            let id = parsed
                .command_id()
                .unwrap_or_else(|| panic!("`:{line}` parsed to a command with no id"));
            assert!(
                Command::by_id(id).is_some(),
                "`:{line}` resolved to {id}, which is not in the registry"
            );
        }
    }

    /// The docs are generated, which only helps if something checks them. Reading
    /// the file back and comparing it to the table is the whole freshness
    /// guarantee; `SHALE_UPDATE_DOCS=1` rewrites the file instead of failing, which
    /// is what you run after editing the table.
    #[test]
    fn the_docs_are_the_registry() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/commands.md");
        let want = Command::docs();
        if std::env::var_os("SHALE_UPDATE_DOCS").is_some() {
            std::fs::write(path, &want).expect("could not write docs/commands.md");
            return;
        }
        let got = std::fs::read_to_string(path)
            .unwrap_or_else(|err| panic!("{path}: {err}"))
            // A checkout with `core.autocrlf` stores the file with CRLF; the
            // generated text is LF. The docs' bytes on disk are git's business,
            // the comparison is about content.
            .replace("\r\n", "\n");
        assert_eq!(
            got, want,
            "docs/commands.md is stale: run `SHALE_UPDATE_DOCS=1 cargo test -p shale-app`"
        );
    }

    /// Ids are the contract agents and docs rely on, so they must be unique.
    #[test]
    fn command_ids_are_unique() {
        let all = Command::every();
        for (i, a) in all.iter().enumerate() {
            for b in &all[i + 1..] {
                assert_ne!(a.id, b.id, "two commands share the id {}", a.id);
            }
        }
    }

    /// Every palette row can be dispatched: the palette calls `action()` on each.
    #[test]
    fn palette_rows_all_have_an_action() {
        for command in Command::all() {
            assert!(
                command.action.is_some(),
                "the palette lists {}, which has no action",
                command.id
            );
        }
    }
}
