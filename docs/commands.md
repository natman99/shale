# Shale's commands

Generated from the table in `crates/app/src/command.rs` — do not edit by hand. A
test fails when this file and the table disagree; `SHALE_UPDATE_DOCS=1 cargo test
-p shale-app` rewrites it.

Every command has a stable **id**: what the docs, the MCP surface and any later
macro language name it by, so renaming a label never breaks a caller. **Keys** are
what to press, and a key that only works in the file tree says so. **Command line**
is what to type after `:` in normal mode. **Args** is how the argument is spelled,
as you would type it.

| id | what it does | keys | command line | args |
| --- | --- | --- | --- | --- |
| `note.save` | Save the note | `ctrl-s` | `:w [name]`, `:write [name]` | `[name]` |
| `tab.close` | Close this tab | — | `:q`, `:quit` | — |
| `tab.close-force` | Close this tab, discarding unsaved edits | — | `:q!`, `:quit!` | — |
| `tab.write-close` | Save, then close this tab | — | `:wq`, `:x`, `:xit`, `:exit` | — |
| `app.quit` | Quit Shale | `ctrl-q` | `:qall`, `:qa` | — |
| `app.quit-force` | Quit Shale, discarding unsaved edits | — | `:qall!`, `:qa!` | — |
| `note.write-all` | Save every dirty note | — | `:wall`, `:wa` | — |
| `app.write-quit` | Save every note, then quit Shale | — | `:wqall`, `:wqa` | — |
| `note.new` | New note | `ctrl-n, n in the tree` | — | — |
| `folder.new` | New folder | `ctrl-shift-n, shift-n in the tree` | — | — |
| `note.add-properties` | Add frontmatter properties to the note | — | — | — |
| `note.rename` | Rename the selected note | `ctrl-shift-r, r in the tree` | — | — |
| `graph.lens` | Choose a lens for the graph | — | `:lens [name]`, `:lens save [name]` | `[name]` |
| `note.move` | Move the selected note to another folder | `ctrl-shift-m, m in the tree` | `:move [folder]` | `[folder]` |
| `note.delete` | Delete the selected note | `ctrl-shift-d, shift-d in the tree` | — | — |
| `trash.show` | Show the vault's trash | — | `:trash` | — |
| `trash.restore` | Restore a note from the trash | `enter in the trash view` | `:trash restore [name]` | `[name]` |
| `trash.purge` | Purge a note from the trash | `shift-d in the trash view` | `:trash purge [name]` | `[name]` |
| `trash.empty` | Empty the trash | — | `:trash empty` | — |
| `note.open` | Open a note | `space f, g f` | `:e`, `:edit`, `:open` | — |
| `jump.back` | Jump back to the previous note | `ctrl-o` | — | — |
| `jump.forward` | Jump forward to the next note | `ctrl-i` | — | — |
| `vault.search` | Search the vault | `ctrl-shift-f, space s` | — | — |
| `theme.change` | Change the theme | — | `:theme [name]` | `[name]` |
| `vault.switch` | Switch vault | — | `:vault` | — |
| `window.new` | New window on this vault | — | `:new-window` | — |
| `theme.export` | Save the palette to a theme file | — | `:theme export <name>` | `<name>` |
| `checker.on` | Turn the spellchecker on | — | `:harper on`, `:harper 1`, `:spellcheck on`, `:spell on` | — |
| `checker.off` | Turn the spellchecker off | — | `:harper off`, `:harper 0`, `:spellcheck off`, `:spell off` | — |
| `checker.show` | Show the checker's note for this word | `K` | — | — |
| `view.raw` | Show the note as source | `space r` | `:raw`, `:source`, `:src` | — |
| `view.live` | Show the note as live preview | `space l` | `:live` | — |
| `view.preview` | Show the note as read-only preview | `space p` | `:preview`, `:view` | — |
| `focus.toggle` | Dim everything but this block | `space d` | `:focus [on|off|block|section]`, `:dim [on|off|block|section]` | `[on|off|block|section]` |
| `typewriter.toggle` | Centre the view on the caret | — | `:typewriter [on|off]` | `[on|off]` |
| `tree.toggle` | Show or hide the file tree | `space e` | `:tree [on|off]` | `[on|off]` |
| `sidebar.toggle` | Show or hide the sidebar | `space b` | `:sidebar [on|off|<view>]` | `[on|off|<view>]` |
| `sidebar.focus` | Focus the sidebar | `ctrl-w l` | — | — |
| `window.left` | Focus the file tree | `ctrl-w h` | — | — |
| `window.right` | Focus the pane to the right | `ctrl-w l` | — | — |
| `note.undo` | Undo | `u, ctrl-z` | — | — |
| `note.redo` | Redo | `ctrl-r, ctrl-y, ctrl-shift-z` | — | — |
| `clipboard.copy` | Copy to clipboard | `ctrl-shift-c, space y` | `:y`, `:yank`, `:clip`, `:copy` | — |
| `clipboard.paste` | Paste text or an attachment | `ctrl-shift-v` | `:paste`, `:p` | — |
| `vault.props` | Show this note's properties | — | `:props`, `:properties` | — |
| `vault.keys` | List the vault's property keys | — | `:keys` | — |
| `vault.sections` | Jump to a section | — | `:sections [pattern]` | `[pattern]` |
| `vault.blocks` | Jump to a block by its id | — | `:blocks [pattern]` | `[pattern]` |
| `note.block-id` | Give the block under the caret an id | — | `:block-id [id]` | `[id]` |
| `vault.query` | Run a saved query | — | `:query` | — |
| `vault.save-query` | Save a search as a query | — | `:save-query [search]` | `[search]` |
| `vault.rename-key` | Rename a property key across the vault | — | `:rename-key [old] [new]` | `[old] [new]` |
| `vault.wordcount` | Count the vault's words | — | `:wordcount [folder]`, `:wc [folder]` | `[folder]` |
| `review.focus` | Review the pending hunks | — | `:review`, `:pending` | — |
| `review.next` | Next pending hunk | `j in the sidebar, ]a in the note` | — | — |
| `review.prev` | Previous pending hunk | `k in the sidebar, [a in the note` | — | — |
| `review.accept` | Accept the pending hunk under the marker | `y in the sidebar` | — | — |
| `review.reject` | Reject the pending hunk under the marker | `x in the sidebar` | — | — |
| `review.open-note` | Open the note the pending hunk is about | `o in the sidebar` | — | — |
| `review.collapse` | Collapse or expand the pending hunk under the marker | `za in the sidebar` | — | — |
| `tab.blank` | New blank tab | `ctrl-t` | — | — |
| `tab.new` | Open this note in a new tab | — | `:tabnew`, `:tabedit` | — |
| `tab.next` | Next tab | `gt` | `:tabnext`, `:tabn` | — |
| `tab.prev` | Previous tab | `gT` | `:tabprev`, `:tabp` | — |
| `tab.close-write` | Close this tab, saving first | `the tab's ×` | `:tabclose`, `:tabc` | — |
| `tab.only` | Close every tab but this one | — | `:tabonly`, `:tabo` | — |
| `tab.pin` | Pin or unpin this tab | — | `:pin` | — |
| `window.split` | Split this pane, stacked | `ctrl-w s` | `:split`, `:sp` | — |
| `window.vsplit` | Split this pane, side by side | `ctrl-w v` | `:vsplit`, `:vs` | — |
| `window.close` | Close this pane, saving first | `ctrl-w q` | `:close`, `:clo` | — |
| `window.only` | Close every pane but this one | `ctrl-w o` | `:only`, `:on` | — |
| `tab.move` | Move this tab | — | `:tabmove <n>` | `<n>` |
| `graph.open` | Show the vault's link graph | `space g` | `:graph`, `:g` | — |
| `graph.flat` | Graph: flat | `2 (graph)` | `:graph2d` | — |
| `graph.local` | Graph: this note's neighbourhood | `[ ] (graph)` | `:graph-local [n]`, `:loc [n]` | `[n]` |
| `graph.global` | Graph: the whole vault | `\ (graph)` | `:graph-global` | — |
| `gm.screen` | Open the GM screen in a side pane | — | `:gm-screen` | — |
| `gm.session` | Open a session note | — | `:session [n]` | `[n]` |
| `gm.random` | Draw a random note | — | `:random [filter]` | `[filter]` |
| `gm.generate` | Generate a note from a saved query | — | `:generate <query> [name]` | `<query> [name]` |
| `insert.callout` | Insert a callout at the caret | — | `:callout [type]` | `[type]` |
| `insert.table` | Insert a table skeleton at the caret | — | `:table [cols]` | `[cols]` |
| `dice.roll` | Roll the dice line or cell at the caret | — | `:roll`, `:reroll` | — |
| `fight.next` | Next turn | `]t` | — | — |
| `fight.prev` | Previous turn | `[t` | — | — |
| `fight.damage` | Damage the marked combatant | — | `:damage <n>`, `:dmg <n>` | `<n>` |
| `fight.heal` | Heal the marked combatant | — | `:heal <n>` | `<n>` |
| `fight.condition` | Set a condition on the marked combatant | — | `:condition <name> [n]`, `:cond <name> [n]` | `<name> [n]` |
| `fight.round` | Advance the round | — | `:round [n]` | `[n]` |
| `fight.inspect` | Inspect the marked combatant | — | `:inspect` | — |
| `fight.sort` | Sort the rows by initiative | — | `:sort`, `:sorti` | — |
| `graph.projected` | Graph: 3D | `3 (graph)` | `:graph3d` | — |

The palette does not list `tab.close-force`, `tab.write-close`, `app.quit-force`, `app.write-quit`, `theme.export`, `review.next`, `review.prev`, `review.accept`, `review.reject`, `review.open-note`, `review.collapse`, `tab.next`, `tab.prev`, `tab.only`, `window.only`, `tab.move`, `fight.damage`, `fight.heal`, `fight.condition`: `tab.close-force` and `tab.write-close` are the
two halves of a promise (`:q!`, `:wq`) rather than rows to browse,
`app.quit-force` and `app.write-quit` are the exit that throws unsaved edits
away and the one that keeps them (not a row to offer next to *Quit Shale* in
a list you pick from), and the `review.*` keys other than `review.focus` mean
nothing while the review view is off screen — which is only when nothing is
waiting.
