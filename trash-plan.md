# P4.10 — Trash: delete stops being the end (design pass, 2026-11-19)

The roadmap calls this "very important" and ruled it **vault-local**: a
`.shale/trash/`, not the operating system's. The audit line says delete already
rewrites links and trash is "the same path with one step added" — checked, and
it is true in a way that makes the feature cheaper than it sounds: **delete does
not rewrite links at all.** A link to a note that is gone is a `ghost` row the
index already carries (`db/index.rs:576`: the notes holding those links "come
back as ghosts the next time each is indexed"). So nothing has to be un-written
when a note comes back — the links were never touched, and the next index pass
re-resolves them on its own.

## What is there now

- `Vault::delete` (`core/src/vault.rs:648`) — `fs::remove_file`, after
  `guard_unprotected` (which is what stops `.shale` and friends being deleted).
- `Vault::delete_dir` (`:662`) — refuses a folder that still holds anything.
- The app's door: `note.delete` / `ctrl-shift-d` / `shift-d` in the tree → a
  prompt that asks for the word `yes` (`workspace/edits.rs:1181`), then
  `apply_prompt` unlinks, clears every tab that was showing the note, drops its
  jumps, and tells the index (`db.note_deleted`).
- The walk already ignores `.trash` and `.shale` (`vault.rs:11`), so a trash
  folder inside the vault is invisible to the tree, the index and the watcher
  without any new exclusion.
- `docs/notes.md:19` currently says deletion is "permanent; there is no trash".

## The design

**One move instead of one unlink.** `delete` becomes: move the file to
`.shale/trash/` recording where it came from, then do exactly what delete does
today — clear the tabs, drop the jumps, tell the index. Everything downstream of
the file operation is already right.

**The trash entry's name is its original path.** `.shale/trash/Deep/Note.md`
means *the note that lived at `Deep/Note.md`*. The path is the record, so there
is no manifest to keep honest and no second place to wonder about. A second
deletion of the same path takes a suffix (`Note.md`, `Note (2).md`, …) and the
suffix is carried in the trash, not in the original path, so a restore still
knows where it belongs.

**Restore is a move back, and refuses if the way home is taken.** If something
else now lives at the original path, the restore says so and changes nothing —
the alternative is silently overwriting a note the reader wrote since, which is
the one thing a trash can be blamed for.

**Purge is the unlink.** `:trash purge <name>` takes one item out of the trash
for good; `:trash empty` does the same to all of them. This is where
`fs::remove_file` survives.

**Folders stay as they are.** Only empty folders can be deleted today, and an
empty folder has nothing to protect — it keeps unlinking directly. A non-empty
folder stays refused. Trash is for notes and attachments.

## Open rulings

1. **Layout** — mirror the path (above) vs a flat store plus a manifest naming
   each item's origin. Mirroring has no manifest to corrupt; a flat store makes
   the trash listing trivially sortable by time.
2. **Retention** — keep until the reader empties it, vs auto-purge after N days.
   Recommendation: keep. The vault is small, the cap question is a policy nobody
   asked for, and a trash that quietly forgets is worse than one that doesn't.
3. **The surface** — where the reader sees what is in the trash and gets a row
   back: a **sidebar view** (`:sidebar trash`, `[`/`]` to reach it, `enter`
   restores, the tree's keys already fit), a **picker** (`:trash` opens one,
   typing narrows it), or both. Recommendation: the sidebar view for browsing
   and `:trash restore <name>` for the command line; one surface, two doors.

## Milestones

**All four shipped 2026-11-19.** Two places where the shipped shape is not what the
milestones sketched: there is **no collision suffix** — every deletion gets its own
stamp directory, so two deletions of the same path are two stamps and never meet —
and the surface is the **sidebar's sixth view** with `:trash restore` as the second
door, which is what the ruling picked. `shift-d` in the trash view purges, reusing
the tree's key for the same verb in a context where it can only mean that.

- **M1 — core.** `Vault::to_trash`, `Vault::trashed()` (path, original
  relative path, when), `Vault::restore`, `Vault::purge`, `Vault::empty_trash`,
  the collision suffix, and the `guard_unprotected` interaction (a note inside
  the trash cannot itself be trashed). Unit tests in `core`, plus a falsification
  battery: a mutation that unlinks instead of moving, one that drops the suffix,
  one that restores over an occupied path.
- **M2 — the app's delete routes through it.** `apply_prompt`'s Delete arm calls
  `to_trash`; the status line says where it went and how to get it back
  (`deleted Deep/Note.md to the trash · :trash restore`), because a trash nobody
  knows the way out of is a note that is still gone.
- **M3 — the surface.** The sidebar view (or the picker, per ruling 3): rows,
  the keys, the palette rows and `:` words, generated docs following.
- **M4 — restore, purge, empty.** The commands, their status wording, and the
  round trip proven end to end: delete → the note's links are ghosts → restore →
  the links resolve again, the tab opens, the tree shows it.

## Known gaps to write down rather than fix

- A restored note keeps its **name**; if the reader renamed the trash entry by
  hand in a file manager, the restore lands wherever the new name points.
- Attachments go to the trash like any other file, but nothing yet tells the
  reader that an embed pointing at a trashed image is now a broken embed — the
  ghost machinery covers links, not `![[…]]` embeds, and that is P4.6's report.
- Trash is per-vault and per-filesystem: a note trashed on one machine and a
  vault synced by Nextcloud on another will show the trash twice. Not solved
  here; the roadmap's sync story is a different phase.
