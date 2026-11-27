# P4.12 — attachment capture: design pass

Ruled in `brainstorm.md` ("Attachment capture ✅"), scheduled as **P4.12**. The renderer
half is real; the capture half is not. This pass says where the line is, what the shipped
shape is, and what needs a ruling before code.

## What already exists

- **The embed is drawn.** `core::markdown::line_image_embed` recognises `![[att.png]]`,
  `![[att.png|300]]` and `![alt](att.png)`; `app/image.rs` decodes and paints it, and the
  graph already carries attachment nodes.
- **A file can be brought into the vault.** `Vault::import` copies an outside file to a
  vault path, and `import_files` (P4.19) runs it for a drop onto the **tree**, accepting
  names `is_image_name` or `is_note_name` recognises.
- **The clipboard is read.** `ctrl-v` and `p` call `cx.read_from_clipboard()` and take
  `.text()` — which quietly drops every non-text entry.

## What is missing

1. **Nothing writes an image into the vault.** There is no path from "the clipboard holds
   bytes" or "a file was dropped on the note" to "a file exists under an attachment folder".
2. **Nothing inserts the embed.** After an import the note is untouched: the reader has the
   file and no way to show it short of typing the path.
3. **A drop on the editor is not a drop at all.** `on_drop::<ExternalPaths>` is registered
   on the tree only; the note's own surface refuses everything.
4. **No config.** There is no `[attachments]` section; the brainstorm's "vault-root or
   adjacent, config" has no key to read.

Two renderer leftovers the brainstorm already owes, and they gate how the captured embed
reads, so they ride along:

- **An embed inside a paragraph is not drawn.** `line_image_embed` works on the whole
  trimmed line, so `text ![[att.png]] text` is prose with brackets in it. A captured embed
  is inserted at the caret, which is usually mid-paragraph — so capture would produce an
  embed that does not render, in the same gesture that created it.
- **An alias suffix reads as "no size".** `![[att.png|Left of the keep]]` splits at `|`,
  fails to parse as a size, and the picture loses its size rather than keeping its alias.

## The clipboard, per platform (measured against the gpui this repo pins)

`ClipboardItem` carries `ClipboardEntry::{String, Image, ExternalPaths}`. The Linux
**Wayland** backend reads image entries (`read_image` walks the image mime types and hands
back `Image { format, bytes, id }`), and so does the Windows backend. The X11 backend has
no image entry — text only. So:

- Wayland (the user's session) and Windows: `ctrl-v` with an image is real.
- X11: the honest answer is "there is no image on the clipboard", said rather than guessed.
- A headless test cannot put an image on the system clipboard, so the paste path is tested
  at the seam — a byte buffer handed to the same capture function the clipboard branch calls.

## Rulings needed before code

1. **Where the file goes.** `attachments/` at the vault root for everything (one folder,
   predictable, what the graph and Obsidian users expect) vs next to the note that embeds it
   (moves with the note, but scatters). The brainstorm says config decides both; the default
   is the ruling.
2. **The name.** The brainstorm rules `YYYY-MM-DD-HHMM-<original-or-hash>.ext` — sortable,
   collision-free. It also buries the original name, which is the part a reader recognises.
   Options: keep the ruled form; or `<original>-YYYY-MM-DD-HHMM.ext`; or the original name
   with a numeric suffix only on collision.
3. **What is captured.** Images only (what `is_image_name` recognises today), or any file
   with an embed form (pdf, audio) — the second widens what "attachment" means everywhere,
   including the graph and the trash.

## Milestones (proposed)

**M1 shipped 2026-11-19** (`crates/core/src/attachments.rs`): `Vault::capture(bytes,
original, folder, fallback_ext, when)` → the vault-relative path it wrote, naming per the
`brainstorm.md` ruling (`YYYY-MM-DD-HHMM-<stem>.ext`, hash stem when the source has no
usable name, `-2`/`-3` only on a collision, never over an existing attachment). 14 tests,
7 falsifications all RED. Two notes from building it: the folder guard and the name guard
collapsed into one on the whole path (the separate folder guard was provably redundant —
the mutation that removed it changed nothing), and `capture_preview`/`is_captured_name`
were written, then deleted as surface nothing calls yet.

**M2 shipped 2026-11-20** (`editor/actions.rs`, `workspace/attachments.rs`): `ctrl-shift-v`
classifies the clipboard once (`Pasteboard`: nothing, text, image, image-in-a-format-this-app
cannot draw) and branches from that. A picture goes through `Vault::capture` and the note gets
its embed **on the row below the caret**, not inline: the renderer draws a picture for a line
that *is* an embed, and cutting the reader's sentence in half is worse than putting the picture
under it. An empty line under the caret is taken outright. A picture wins over text sitting
beside it on the clipboard (programs that put a picture there often leave text too). An
unshowable format and a read-only note are refused by name, nothing written, status line says
so. 9 app tests, 9 falsifications all RED. One hook added for testability:
`MarkdownEditor::attachment_paths` (which files the view can resolve an embed against) —
without it, "the window refreshed the file list" has no observable consequence.

**M3 shipped 2026-11-21** (`workspace/attachments.rs`, `workspace/render.rs`): a file
dragged from outside onto a note's surface is captured by the same rule a pasted
picture is — `attachments/`, timestamp-plus-original name — and the note gains its
embed below the caret. The pointer chooses **which note** (the pane's own index travels
with the drop, not the active pane), the caret chooses **where in it**, because the caret
is the only position a note has. A file Shale cannot draw is skipped by count out loud; a
read-only note refuses the whole drop. 4 more app tests, 7 falsifications all RED.

**M4 shipped 2026-11-21** (`core/markdown.rs`, `preview.rs`, `image.rs`,
`editor/render.rs`, `line/mod.rs`): one embed parser (`embed_at`) now answers both
questions — "is this row nothing but an embed" and "where in this row does an embed sit,
and what bytes does it cover" — and the size suffix survives an alias: the target is the
first `|` part, the last size part wins, and an alias is never read as a size. An embed
inside a sentence hides its source and paints the picture over a **room**: blank columns
measured from the picture's width, recorded on the piece that replaces the embed's bytes,
so the wrap model and the paint agree about how much ground the picture holds. The room is
atomic like a curly quote — a wrap that lands inside it keeps the whole room — and a click
inside it answers with a byte of the embed, which is what brings the source back under the
caret (ruling 13). The line grows to the picture's height. 2 paint tests, 6 falsifications
all RED.

Three things that cost time and are worth keeping. The hidden ranges a row is cut from are
walked **in order** and the walk stops at the first range already passed, so an embed
appended after the `![[` and `]]` markers live preview already hides is walked straight
past and its source left painted: sorted in with them. A test's tell for "the picture
arrived" is the picture's **name** being gone, not its `![[` markers — preview hides the
markers on its own, so a frame before the decode passes a marker-shaped assertion. And
gpui reports a decoded image in **device** pixels: the editor's own units are logical, so
the room is `width / scale_factor`, and a test that compares against the file's numbers
without dividing fails on a HiDPI display.

Two things that cost time and are worth keeping: gpui refuses a hit test for a window
whose **last input was the keyboard** (`Hitbox::is_hovered`), so a pointer-driven test has
to `simulate_mouse_move` before it dispatches anything — which is also why a real drag
works, since the pointer is already moving. And a file drop is delivered as a `MouseUp`
carrying the active drag payload, so a test dispatches `FileDropEvent::Entered` then
`Submit` through `cx.update(|window, cx| window.dispatch_event(..))` — going through the
workspace entity instead re-enters its own update and gpui refuses the borrow.

- **M1 — the seam.** `core`: a capture function that takes bytes, a suggested name and the
  config, and returns the vault-relative path it wrote, without knowing anything about
  clipboards or windows. Unit tests + falsifications (a name that collides, bytes that are
  not a picture the app can show, a folder that does not exist yet).
- **M2 — the paste.** `ctrl-v` in a note: if the clipboard's entries carry an image, capture
  and insert `![[name]]` at the caret; if they carry text, paste text exactly as today. The
  two branches are one decision, made once, in one place.
- **M3 — the drop.** `on_drop::<ExternalPaths>` on the note's surface: capture each accepted
  file and insert its embed at the caret, reusing the tree's import for the file half.
- **M4 — the two renderer leftovers.** An embed that sits inside a paragraph is drawn (the
  line's other text stays text), and `|alias` keeps the picture at its size instead of
  losing it.
- **M5 — config, docs, graph.** The `[attachments]` keys, `docs/` following, and the graph's
  attachment nodes fed by what capture wrote. **Shipped 2026-11-27.** One key,
  `[attachments] folder`, default `attachments`, named in the starter; both doors (paste
  and drop) read it, and the embed spells whatever it says. The value is checked by the
  capture that writes with it, not by the parser: a dot-folder or an empty one is said at
  the paste, nothing is written, and the config is not silently repaired behind the
  reader's back. The graph needed no new machinery — `note_captured` already refreshes the
  file list the scan resolves embeds against — so the milestone's graph half is the test
  that says so. Two things worth keeping: the folder rules live in *one* place
  (`checked_rel` + `guard_unprotected` in `Vault::capture`), so a config value cannot be
  valid at parse time and refused at write time; and `docs/notes.md` carried a "not built
  yet" line for M4's inline embeds a week after M4 shipped — a shipped milestone owes its
  docs sentence in the same round, or the next reader prices the feature as missing.

## Known gaps to write down rather than fix

- A captured image is a **file**, not a note: it goes to the trash like any file, and an
  embed pointing at a trashed image is a broken embed the ghost machinery does not cover —
  that report is P4.6's.
- X11 has no image clipboard in this gpui; capture there is drop-only.
- Nothing inspects the bytes to confirm they are the picture the extension claims; the
  renderer already fails honestly (no image, no crash), and re-encoding on the way in is a
  cost this feature should not pay.
