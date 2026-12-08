# Notes, folders, and links

## A note is a file

There is no database of notes: the `.md` files are the notes, and Shale's index
(`.shale/shale.db`) is a cache that can be deleted at any time. The file tree is
the folder, not a view over an import: folders are real folders, and a note's
name is its filename.

Shale never treats a dot directory as vault content. `.shale/`, `.obsidian/`, `.git/` and
anything else starting with `.` are ignored by the walk and refused by create/rename/delete,
so you cannot delete the vault's machinery by accident.

**Creating** a note: `ctrl-n` (or `n` in the tree) asks for a name and starts holding one
the folder does not have — `untitled 1`, selected — so Enter alone makes the note; the
file is born with that name as its heading, and the caret is on the line under it in
insert mode. `gD` on a link that resolves to nothing creates the note (heading and all)
and follows it; the start block in a blank tab offers `new note` as a row.

**Deleting** (`shift-d` in the tree, `ctrl-shift-d`) moves the file to the vault's
trash, at `.shale/trash/`, under the path it had, after asking for the word `yes`.
Nothing else changes: the links that pointed at the note were never rewritten, so
they read as broken while it is away and resolve again the moment it is back. A
folder can only be deleted when it is empty, and an empty folder is unlinked rather
than trashed — there is nothing in it to protect.

**Getting a note back** is `:trash`, which puts the sidebar on its trash view: one
row per deleted note, saying where it came from and when it went in, and `enter`
puts it back. `:trash restore <name>` names it through the picker instead, and what
you type there narrows the list rather than having to match it. A restore refuses,
and changes nothing, if something else has taken the original path since — the note
stays in the trash, and the status line says which is which.

**Purging** is the unlink: `shift-d` in the trash view, `:trash purge <name>` for
one note, `:trash empty` for the whole folder. Each asks for `yes`, because this is
the point after which there is no way back. **Renaming** (`r` in the tree,
`ctrl-shift-r`) rewrites the wiki-links that
pointed at the old name, in every other note and in the open one when it has no
unsaved edits.

## Naming a note

A tab with no file is not "nothing open": it is a note you are writing. The
first line you type is its name, and `:w` takes it:

```markdown
# Shopping list
milk
bread
```

A note made by `ctrl-n` or by `gD` skips this step: it is born with its name already
written as its first line (see *Creating a note* above), so the rule below is about the
tabs you start empty.

`:w` writes `Shopping list.md`. The name is cleaned, not copied: markdown block
markers (`#`, `-`, `>`, `1.`) and the characters a filesystem refuses fall out,
the name is capped at 60 characters, and it can never be a hidden file or sit
above the vault. If the name is taken you get `Shopping list-2.md`, because two notes
that open with the same line are the common case and you were not choosing a name.

To choose one, `:w <name>`:

```
:w areas/2026 plans
```

A name you type is treated differently from a name that was inferred, in two ways:

- it may place the note in a folder (`areas/2026 plans.md`), and
- if it collides with a note that exists, it is **refused** rather than quietly
  suffixed. A typed name is a specific request, and `plans-2.md` is not what you
  asked for.

And `:w <name>` on a note that **already has a file** refuses out loud:

```
a.md already has a name: :w writes it, :move takes it to another folder
```

The command line will not clone or move a note by accident. Two other verbs do the
moving, and they answer different questions:

- **Rename** (`r` in the tree, `ctrl-shift-r`) takes a **name**, and the name lands
  **beside** the note it renames. `inbox/Deep` from `notes/a.md` is
  `notes/inbox/a.md`.
- **Move** (`:move [folder]`, `m` in the tree, `ctrl-shift-m`) takes a **folder**,
  named from the vault root, and keeps the note's name. `:move inbox/` from
  `notes/a.md` is `inbox/a.md`, and `:move /` is the vault's top level — the note
  leaves its folder and keeps its name. Typing a folder that is not there offers to
  create it, and `:move` with nothing typed opens a picker of the folders the vault
  holds, with **top level** as its first row.
- **With the mouse**, drag a note out of the tree and drop it: on a **folder row** to
  put it in that folder, on **another note's row** to put it beside that note, or on
  the **empty space below the rows** to bring it to the top level. The note keeps its
  name and the links follow, exactly as with `:move`. A folder row does not lift: a
  folder cannot be moved yet, because the notes inside it spell out the folder's name
  and nothing rewrites those.

A third way a file arrives is the drag from **outside** the vault: drop it on the tree
and it is copied in, into whichever folder the pointer let go over (see
[keys.md](keys.md)). Dropped on a note's own surface instead, the same file becomes
an attachment that note asks for — see *Pictures* below. Only a markdown note or an
image is taken — `png`, `jpg`, `jpeg`, `gif`, `webp`, `svg`, `bmp` — and nothing that
is already there is overwritten: a taken name is refused by name, because dropping
the same screenshot in twice is ordinary and quietly replacing the note the author
has been embedding is not. A file that already lives in the vault is refused as well;
inside the vault, files **move**, and a move takes the links with it.

Both rewrite the links that point at the old path: a link that spells the folder the
note left follows it, and a link that spells no folder stays exactly as written,
because a bare name resolves wherever the note went. That difference is the whole
reason the two are separate verbs.

### Other names the same note answers to

A wiki-link is matched against the vault in this order: the exact path, the path with
`.md` added, and a file whose name matches ignoring case. A fourth name belongs to the
note itself: what its `aliases:` property declares.

```markdown
---
aliases:
  - anon
  - the masked one
---
```

`[[anon]]` opens that note, `![[anon]]` embeds it, the hover card previews it, its
backlinks list counts the link, and the link is tinted as resolved rather than as a dead
end — one rule set, so no two surfaces disagree about what the name means. The rule is **additive** — it is consulted only
when the three file rules have found nothing — so a note called `Test.md` keeps its own
`[[Test]]` even if some other note declares `Test` as an alias. Two notes declaring the
same alias tie-break the way a case-insensitive stem tie does: shortest path, then
alphabetical.

Obsidian deliberately writes `[[Real name|alias]]` when you complete an alias, so its
links keep working in other tools. Shale resolves the short form too, which lets a link
stay short and lets it survive a rename: the alias travels with the note, and the next
index pass re-files every link that named it.

## Saving

Autosave is on by default and writes a note:

- after two seconds of not typing (`editor.autosave_after_ms`),
- when the window loses focus,
- before a quit, a vault close, or a signal.

`:w` and `ctrl-s` do the same write now that a blank tab has a name to take. The
tab's dirty dot in the bar is per-tab, and an exit owes **every** tab: `:wq`, a
quit with autosave on, a blur and a window-manager close all write them all.

With autosave **off**, a quit is refused when any tab is dirty, including a note you are
not looking at, and the bar says which one. `:q!` throws the edits away
on purpose; `:wq` writes on purpose.

## Links

Wiki-links resolve against the vault:

```markdown
[[Another Note]]              # by name
[[notes/Another Note]]        # by path
[[another note|Aliased]]      # with an alias
[[Another Note#A heading]]    # a heading anchor (`gd` lands on that heading)
[[Another Note#^goblin]]      # a block anchor (`gd` lands on that block)
```

Resolution tries the exact path, then the exact path with `.md` added, then the
stem case-insensitively. An alias and a `#heading` anchor are cut from the target
before that happens, so both resolve to the note.

Resolved links are tinted, unresolved ones are dimmed — and a note's `aliases:` count
as its name, so a link to one is resolved (see *Naming a note*). `gd` follows the link under
the caret (`gx` is the older spelling of the same thing), `ctrl`+click is the
mouse door, and `gD` makes the note first when the link resolves to nothing. A
note `gD` creates lands **beside the note you are in**, on the assumption that a link
written from a folder is meant to live in that folder, unless the link spells a path,
which is honoured exactly.

An anchor is matched case-insensitively against the heading text. A heading that
has gone missing opens the note at the top and the status bar says which heading it
could not find, rather than dropping you somewhere plausible. A `#^id` anchor is a
different kind of question and is matched case-sensitively against a block id, because
the spelling decides which kind it is — Shale never guesses from the text. A block that
has gone missing leaves the note open and says which block it could not find.

**A block can be named.** `:block-id [id]` writes an id on the block the caret is in:
six characters if you give no name, your name if you do. It lands at the end of the
block's last line, or — for a table, quote, callout or code fence, which have no last
line an id could sit on — on its own line below a blank. It is **one edit**, so one `u`
takes the id and its blank line back together. An id is letters, digits and `-`,
case-sensitive, and it is never hidden: it is drawn dim, because it is text in the note
and other tools should be able to read it. `:block-id` refuses a second id on a block
that already has one (and names the id it has, since that is the one you will want to
paste into a link), refuses an id outside that grammar, and refuses an id another note in
the vault already uses. A heading can carry one too; it names the heading line, not the
section, and the heading still answers its own name.

The block is a text object while it is nameless: `i^` / `a^` act on exactly the span an id
would sit on, so `di^` deletes what `:block-id` labels (see *Keys*).

Backlinks are computed (the index keeps them, and the graph draws them), and an
agent can ask for them with the `backlinks` MCP tool. There is no backlinks panel
in the window yet.

## Embedding another note

A line that is nothing but an embed shows the other note inside this one:

```markdown
![[Another Note]]              # the whole note
![[Another Note#A heading]]    # one section of it
![[Another Note#^goblin]]      # one block of it
```

The body is live, not a screenshot: it re-renders when either note changes, and it
is styled by the source note's own markdown. A section that no longer exists shows
a badge naming what is missing instead of showing nothing; a missing block says
`no block "^goblin" in gift.md`, in the badge's own words. A block is one paragraph,
one list item with its children, one whole quote, callout, table or code fence, or one
heading line — the same atom the id was written on. Embeds nest, with a cap;
past the cap a block shows the name it would have expanded and nothing else.

**A badge is a door, not a caption.** Clicking one opens the note it names, the same door
`gd` opens on the `![[…]]` line, so a block that refused to expand still gets you where you
were going.

**Resting the pointer on a link previews what it points at.** A card opens below the
link with the note's first lines, rendered the way the note renders and the way the
link means: `[[note#Heading]]` previews that section, not the top of the note. If the
note is open in a tab, the card shows it as you have it, not as the disk has it. It
says how many lines it left out, it hangs under the link rather than under the line it is
written on, and it never takes the keyboard: your next keystroke is still meant for the
note. It closes when the pointer leaves the link, and on `escape`, which is there for the case
where you start typing without touching the mouse and need to see the text under the card.
`K` over the link opens the same card from the keyboard — the checker answers first, since a
word with a squiggle under it has a specific answer. Scrolling moves the card with its link and then asks the pointer again what it is
on: still on the card or the link, it stays; somewhere else in the note, it goes. The same
rule runs for the spelling popup, which follows its word the same way.

One setting covers the card's appetite: `[links] hover_aliased = false` in
`.shale/config.toml` keeps it off a link whose **shown text is not the note's name** —
the `|label` you typed, or the alias the note declares — while plain `[[note]]` links
keep theirs. A note written mostly in aliases stops answering on every line under the
pointer. Following any link, aliased or not, is the same either way.

**The block is editable, one level at a time.** Click inside the body, or put the
caret on the `![[…]]` line and press `ctrl-]`. `ctrl-o` comes back out, and so does
clicking the host's own text; `escape` never does, because `escape` belongs to
whatever command you were halfway through typing. Only the block the caret is in
takes edits; the same note embedded twice shows the second copy as a view. `gd` on
the `![[…]]` line is a different door: it opens the embedded note in the tab you are
in, the way it does for any other link, and `ctrl-o` walks back.

**The seam is a buffer boundary, and everything buffer-scoped stops there.** `w`,
`$`, `0`, `gg` and `G` stop at the edge of the block, and `/` searches the note you
are in rather than what is embedded in it. There is one scroll bar, the host's: the block
has no viewport of its own.

Editing an embedded note is editing that note. Its tab's dirty dot lights even when
the caret is three rows inside the host, `:w` writes host and embed together, and a
note you have typed into that has no tab of its own gets one. `:rename` follows the
caret, so it renames the note you are actually standing in, and `:w newname` refuses
inside an embed because it would clone one. Raw mode draws the `![[…]]` line and no
body, so `:raw` steps you out of the block instead of leaving the caret on text that
has stopped being drawn.

## Pictures

A picture can live in the vault beside the notes, and a note asks for one with the
same embed syntax it uses for another note:

```
![[attachments/2026-11-20-1430-map-of-the-keep.png]]
```

A line that is nothing but an embed like that is drawn as the picture.

Pasting a picture off the system clipboard (`ctrl-shift-v`) writes it into the vault
and puts that line on the row below the caret. The file lands in `attachments/` at
the vault root — or in whatever folder `[attachments] folder` names in
`.shale/config.toml` — named for the moment it arrived and the name it arrived with.
A capture never overwrites a file that is already there — a second copy of the same
picture gets a `-2` on the end — and a picture that arrives with no name of its own
is named for what it is: eight digits of a hash of its bytes. A folder the vault
cannot write (a dot-folder, where Shale keeps its own files) is said at the paste
that tried to use it, and nothing is written.

A format Shale cannot draw is refused rather than filed away: the status line says
what was refused and nothing is written. A read-only note is refused the same way,
because the file would be real and the note would have no way to ask for it.

A picture dragged from a file manager onto the note's own surface is captured by the
same rule — same folder, same name — and the note gains its embed below the caret.
Where the pointer lands decides which note takes it, so in a split window the left
half taking a picture is the left half's note. Dropping the same file in the file
tree instead files it in a folder and asks nothing of any note: the tree answers
"where does this live", the note answers "this note wants it".

An embed in the middle of a sentence is drawn too: the picture takes a **room** —
blank columns measured from its width — where its own source hides, the sentence
flows around it rather than under it, and clicking inside the room brings the source
back on the row the caret is editing. A size survives an alias, so
`![[keep.png|the map|300]]` is 300 wide and called *the map*. A captured picture
still gets a line to itself, which is the line the renderer has always drawn.

Whatever the folder, a picture a note asks for joins the **graph** as an attachment
node, with the note that asked for it on the edge: the file is a file the vault owns,
not a decoration on one note.

## Finding things

| door | what it does |
| --- | --- |
| `space f`, `gf`, `:e` | quick-open: a fuzzy list of every note; the match is a subsequence of the name or path |
| `ctrl-shift-f`, `space s` | vault search: every line that holds what you typed, or every note that answers an operator (below); choosing a row opens the note |
| `/`, then `n` / `N` | search the note that is open |
| `:wordcount [folder]` | words in the vault, or in one subtree (needs the index) |
| `:sections [pattern]` | jump to a section: the open note's outline with no pattern, every section in the vault that holds the pattern with one (the vault-wide half needs the index) |
| `:blocks [pattern]` | jump to a block by its id: the open note's ids with no pattern, every id in the vault that holds the pattern with one (the vault-wide half needs the index) |
| `:block-id [id]` | give the block under the caret an id; one `u` takes it back |
| `space g` | the graph, whose filter strip narrows by `orphans` / `missing` / `tags` and by a line holding the same operators as the vault search |

`:sections` answers about headings. With no pattern it lists the sections of the note
on screen, in reading order and indented by depth, and choosing one puts the caret on
that heading — the outline pane's information without the pane. With a pattern it lists
the vault instead: every section whose text holds what you typed, each row naming the
note it lives in, and choosing one opens that note on the heading. The two halves read
different things on purpose. The open note is answered by its buffer, so a heading you
have just typed is already in the list and a heading you have moved is not jumped to by
a stale line number; the rest of the vault is answered by the index, which is the only
thing that knows about the notes you have not opened.

`:blocks` answers about block ids and splits the same way, for the same reason. With no
pattern it lists the ids in the note on screen, in reading order, each row labelled by
the block's first line and detailed with the id, what kind of block it is, and the line
it starts on; choosing one puts the caret on the block's first line. With a pattern it
lists the vault: every id that holds what you typed, in any note, including the notes you
have never opened. A note with no ids says so and points at `:block-id`; a vault with no
index says it cannot look, which is a different answer from having nothing to find.

### Asking with operators

A plain query is matched literally, line by line, exactly as it always was.
Operators narrow **which notes** that search runs over, and on their own they ask for
notes rather than lines, so `tag:monster` gives one row per monster.

| operator | asks |
| --- | --- |
| `tag:monster` | the note carries that tag, from body `#tags` or the `tags:` property |
| `path:notes/` | the path matches — a substring if you type no wildcards, otherwise `inbox/**`-style globs |
| `link:Zhentarim` | the note links to that note, by name; a link to a note that does not exist yet still counts |
| `prop:cr<=5` | a property compared: `=` `!=` `<` `<=` `>` `>=`, or the key alone for "writes it at all" |
| `modified:7d` | indexed as changed in the last 7 days, or on/after a date like `modified:2026-11-01` |

Operators **and** together, and text can sit beside them: `tag:monster prop:cr<=5
lair` means the line `lair`, in the low-cr monsters. A value with a space is quoted:
`tag:"big bad"`, `prop:"Max HP">=10`.

A note row shows its name and then **the line that answers**, with the part you
asked for brighter than the rest:

```
goblin   tags: [monster, goblinoid] · notes
goblin   Digs in a [[lair]]. · notes
goblin   cr: 5 · notes
```

A `link:` quotes the line holding the `[[…]]`; a `prop:` quotes the frontmatter
line and forwards the value the *note* wrote rather than the bound you typed, so
`prop:cr<=5` on a note reading `cr: 3` shows the `3`. `path:` and `modified:` have
no line to quote, so they answer with facts about the file: the folder, and
`modified 2026-11-02`. The quote comes out of the note, not out of the index: if a
note has been edited since it was indexed, its row shows no quote at all rather
than a line it no longer holds.

A line longer than the row is cut **around the match**, not at its start, with `…`
marking what was left out — the head of a long sentence is not the part the query
named. Several operators split the row's evidence budget, so `tag:monster link:lair`
shows both quotes with both keys rather than one long quote and a dropped second.

Two things it refuses rather than guesses at:

- **A near-miss operator is said out loud.** `tags:monster` (with an `s`) would
  otherwise search for that literal string and answer "0 of 0 matching", which
  reads as an empty vault rather than a typo.
- **A comparison never casts.** `prop:cr<=5` reads only the notes where `cr` is a
  number, so a note that says `cr: low` is not ranked as a low challenge rating.
  Ask about the prose directly with `prop:cr=low`. Likewise `prop:cr<=low` is
  refused instead of quietly meaning "cr at most 0".

Operators are answered by the vault index (`.shale/shale.db`). With the index off
they say so rather than answering zero; plain text search does not need it.

## Markdown that Shale does something with

- **Headings** own the rows below them, which is what folding is built on (`za`,
  `zc`, `zo`, `zd`, `zM`, `zR`), and what the graph's tag and link extraction reads.
- **Tasks** (`- [ ]`) continue on `enter`: a new row gets the marker. Clicking a
  box to check it is not built yet.
- **Tables** are a model, not text: cells, lookup, row and column editing and
  moving. `DD` deletes a column, `|` and `\` insert one, `alt+hjkl` moves the row
  or column under the caret, and the ordinary motions snap to cell boundaries.
- **Callouts** (`> [!note]`) get their marker and an accent colour drawn from the
  palette, and `> [!note]-` starts folded. The marker is markup, not prose (ruled
  2026-10-28), and that is what keeps the callout's own words from reading as part of the
  block's text. Two kinds are session-linked (roadmap P7.10):
  - `> [!cue] Track Name` marks a track to play. A flag rides the gutter, and the
    section the cue sits in is painted beside the header (`→ The Fall`); clicking
    that hint copies the cue to the clipboard — the callout's body when it has one
    (park a song link inside the box), the track name otherwise. Shale never plays
    anything — the GM screen is the notification.
  - `> [!counter] Name` with a body row that is just `4 / 5` marks a counter. A
    clock rides the gutter, and a bar grows after the number row, painted from the
    numbers. Clicking the bar ticks the number up by one and stops at the maximum;
    right-clicking winds it back and stops at zero; the numbers stay plain text in
    the note — the bar is paint, never buffer.
  Both work inside embeds: a click on an embedded row's bar edits the note that
  row belongs to, and that note gets a tab of its own if none shows it. The
  pointer turns into a hand over both painted bands, exactly where the click
  answers.
- **Dice** — a line that starts with `!p` gets its odds painted after the line:
  `!p d20+3 vs AC16` reads out `40% hits · avg 13.5 · crit 5%`. See
  [Dice readouts](#dice-readouts) for what the words mean.
- **Images** referenced from a note are drawn inline in the rendered views.
- **Tags** (`#tag`) are indexed and drawn in the graph as their own nodes, with
  OKLCH hues derived from the palette.

### Dice readouts

A line whose first word is `!p` asks Shale to work out the odds of the dice that follow it,
and paints the answer at the end of that line. Nothing is written into the note: the
readout is drawn, and taking it away is deleting the line that asked.

```markdown
!p d20+3 vs AC16          40% hits · avg 13.5 · crit 5%
!p d20+3 vs DC 16         40% passes · avg 13.5 · crit 5%
!p 2d20kh1+3 vs AC16      64% hits · avg 16.8 · crit 9.8%
!p 2d8+4                  avg 13 · 6–20
```

- **Meeting the number is enough.** `vs AC16` means 16 or better, because an armour class
  means you hit it. `DC` is an alias for `AC` — the arithmetic is one rule with two
  vocabularies, and only the word in the readout moves.
- **A natural 20 lands and a natural 1 does not**, when the roll is one twenty-sided die
  showing one die — which includes advantage and disadvantage (`2d20kh1`). That is also the
  only case with a crit chance, and the crit range is 20 alone. A roll that cannot reach its
  number still hits on a 20.
- **No target, no probability**: the line gets the average and the range instead.
- **A refusal says so.** A line that does not parse, or a roll too wide to work out, puts its
  refusal where the number would have been, rather than going quiet — a blank cannot be told
  apart from a line the app never noticed.
- **A code fence is quoted text**, so a `!p` inside one is not a request.
- **The spelling and grammar checker stays off the line.** A `!p` line is a question asked
  of the app, not a sentence, so it gets no squiggles and no count in the status bar.
- **A narrow pane shortens the readout rather than clipping it.** When the whole readout
  would run past the edge of the column, the line keeps the one figure that matters —
  `40%`, or `avg 13` for a roll with no target, labelled so it cannot read as part of the
  sentence. If even that has no room, the line's gutter takes a small die mark and the
  figure comes back when you hover the line.

**Hovering the line, or `K` on it, opens the long form.** The card is the same surface a wiki-link opens,
and it says what the margin has no room for: the average and the range, the target's chance
in the words the line itself used, the d20's exceptions (`needs 13+`, `advantage`), and every
total drawn as a bar — when there are twelve or fewer of them, which is the point where a
distribution is a shape a reader can hold rather than a curve. A wider roll stops at the
summary. A line the grammar refused gets the sentence the chip had no room for.

The card belongs to the **line**, not to the readout at its end: the pointer can be anywhere
on it, including when the readout has been shortened to `40%` or pushed into the gutter. A
`!p` written inside another note's block gets neither readout nor card — the borrowed lines
belong to the note that holds them, and answering from the wrong buffer would be a lie about
the vault.

This is not a probability calculator. Improved-crit ranges, exploding dice and rerolls are
refused rather than invented; there are websites for that.

### Rolling dice (`!r`)

A line whose first word is `!r` asks Shale to **roll** the dice that follow it. Put the
caret on the line and run `:roll` (or `:reroll` — one command; the first roll and a
reroll are the same verb). The dice are rolled once, and the result is written into the
line itself:

```markdown
!r 1d20+5 vs AC16 (Thane) → 17 [12, +5]
```

- **The file is the record.** The result is plain text in the note — it survives export,
  a crash, and a deleted `shale.db`. Nothing re-rolls silently: re-opening the note reads
  the annotation, and only `:roll` rolls. A reroll replaces the old result; the line
  never carries two.
- **The brackets are the dice.** Kept dice first, in the order they fell, then the
  modifier with its sign, then a bar and the dropped dice — `4d6kh3 → 15 [6, 5, 4 | 1]`.
  The printed numbers sum to the total, so you can check the arithmetic by eye. A
  subtracted term shows its dice negated (`2d8-1d6 → 10 [3, 7, -5]`) for the same reason.
- **The grammar is the `!p` one, widened**: several terms (`2d8+1d6-2`), percentile
  (`1d%`), keep clauses, `vs AC16` / `vs DC 15` / `vs 15`, and an attribution label —
  `(Thane)` names who rolled and means nothing else to the app.
- **The chip says what the text cannot.** Against a target, the line's readout becomes
  the verdict: `hits AC 16`, `fails DC 15`, `falls short of 15`. An unrolled line reads
  `not rolled — :roll`. A rolled line with no target gets no chip at all — the number is
  already in the line, and restating it is noise. Preview has no caret, so there the line
  reads just `not rolled`, and `:roll` there answers `preview has no caret — :live to
  roll`: the affordance never promises what the view cannot do.
- **The cue wears a badge.** In live preview a `!r` line the caret is not on hides its
  marker, and a small die pill is painted where the marker was — the line reads as a cue,
  not as syntax. The marker comes back on the line the caret stands on, like every hidden
  marker, and the file always keeps the `!r`: the pill is paint, not text.
- **Rolls are queryable.** Every rolled line has a row in the index's `rolls` table
  (`note, expr, total, dice, ts`), so "every nat 1 this campaign" and per-session roll
  history are saved queries. The table is a cache of the annotations: delete
  `shale.db` and the rows come back from the notes, at the cost of the exact second.
- **The roll is an ordinary edit.** It marks the note dirty, autosaves like any change,
  and `u` takes the result back — annotation and table row both, on the next index pass.
- **The checker stays off the line**, exactly as with `!p`: request lines are questions
  asked of the app, not sentences.

## Properties (frontmatter)

A note that opens with a `---` block has properties, and Shale reads them into the
vault index: one row per value, with the kind worked out from the value itself. `hp: 7` is
a number, `died: 2024-01-31` a date, `ally: "[[Zhentarim]]"` a link.
`:props` prints what the index holds for the note your caret is in.

You can see which case you are in. The block sits on a band of its own, with a hairline
along its top and bottom edges, in the palette's `frontmatter_block_bg`: the same claim
a fenced code block's background makes, that these rows are one thing. Nothing inside
the block is hidden — the dashes, the quotes and the brackets are all still there,
because they are the data, not syntax. A block's fences keep the dashes the file holds —
they are not drawn as a rule across the page — and the fences and the keys are drawn in
the palette's `frontmatter` colour. A block the parser refuses, and a `---` at the top
of a note that never closes, are drawn in the colour of an error, because in both cases
the note has **no** properties at all. A `---` at the top followed by prose is still a
thematic break: the line after the fence decides whether someone meant a block.

The block is also a region you can fold. Either `---` is a handle — click it, or put the
caret on it and `zc`/`zo`; `zM` folds it along with the sections — and a closed block is
one row with a count of the rows it hides. A block the parser refused keeps its error
colour and refuses to fold: the thing wrong with the note is the thing the reader has to
be able to see.

To see the vault's whole vocabulary at once, `:keys` (the palette's **List the vault's
property keys**) lists every key any note writes: how many notes write it, how many
values it holds, and every kind those values come as. A key whose values disagree —
`cr: 5` in one note and `cr: low` in another — is shown with **both** kinds brought
forward, because the disagreement is the thing worth seeing, and this is where it is
said rather than a warning on every save. Choosing a key puts `prop:key` in the search
field: the search is what lists the notes writing it, and the question can be widened
from there.

The same pane reached from **Rename a property key across the vault** (`:rename-key`)
renames a key everywhere it is written. With both names typed — `:rename-key cr
challenge` — it runs at once; with one it asks for the other, and with none it opens
the key list first, which is the only way to rename a key with a space in it. The
rewrite touches the key and nothing else on the line: the value, its quotes and a
trailing comment stay byte for byte. It stops at the block, so a statblock that says
`cr: 5` in prose is left alone, and it stops at nesting, so an inner key of a map
under `data:` stays where its author put it. A note that is open with unsaved edits is
never rewritten behind your back — it is skipped and named in the status line, which
also says how many notes did change and, if the vault declares the key in
`.shale/props.toml`, that the declaration still names the old spelling.

To start a block on a note that has none, the palette's **Add frontmatter
properties** writes one at the top with `aliases:` left empty, and puts the caret
after the colon so the first thing you type is the alias. The field is empty on
purpose — the command starts the properties rather than guessing at them — and an
unfilled `aliases:` is a key the note writes without being an alias for anything. It
is the field worth starting with: a note answers to its aliases as a link target, so
that line is what makes `[[the green one]]` reach the note you call by a nickname.
It is one undo step, and `u` takes the whole block away. On a
note that already has a block it moves the caret into that one rather than
writing a second, because two blocks at the top is a note whose properties are a
coin flip. Inside an embed it writes the embedded note, the same rule `:w` and
`:rename` follow: the caret decides.

What Shale reads: `key: value` pairs, block lists (`- item`) and flow lists
(`[a, b]`), quoted values, comments, and JSON frontmatter. What it does not read:
nested maps, block scalars (`|`, `>`), anchors and explicit tags. Those are still
indexed, as `nested`, and show up in `:props` badged "not read". **Shale never rewrites
the block**, so whatever a plugin wrote survives untouched.

Two rules worth knowing:

- **A kind is inferred from the value, not guessed at.** `yes`, `no`, `007`, `0x1f`
  and `1/4` are text, because a query that reads them as something else is wrong
  quietly rather than loudly. To make a key numeric vault-wide, declare it in
  `.shale/props.toml` (`cr = "number"`); a declared-numeric key reads `cr: 1/4` as
  0.25 for queries, and the note keeps the text you wrote. Declare `session` numeric
  for the same reason: as text, `Session 10` sorts before `Session 2`, and every
  chronological query inherits that mistake. A declaration never *casts* a value that
  cannot carry it: `session: tonight` stays text, and `:props` shows the key holding
  two kinds, because a disagreement you can see beats a wrong answer you cannot.
- **The block is not prose.** The spell and grammar checker ignores it, so a key you
  spell your own way is not a typo.
- **A property is a link when the whole value is one `[[…]]`, and it is painted as one
  only then.** It becomes an edge to the note it names, quoted or not. A heading anchor
  names a section of a note and not part of its name, so `region: "[[Waterdeep#Government]]"`
  is an edge to Waterdeep while the property keeps the anchor you typed. A value with two
  links in it — `group: [[Federation]] [[Empire]]` — is text, not one broken link: write a
  list, one link per item, which is also the only shape strict YAML and therefore Obsidian
  reads. In prose live preview hides a link's brackets, an aliased link's target and a
  markdown link's URL; inside the block nothing is hidden, because the brackets are the
  whole difference between a link and a string and the value on screen should be the value
  in the file.

Keys keep their case and their spaces: `Max HP` and `max hp` are different keys, and
nothing renames them for you. A key the note writes twice keeps both rows, and
`:props` says so.

## Saved queries

A question worth asking twice is worth keeping, and Shale keeps it the way it keeps
everything else: a plain text file you can read, edit and commit. A `.shq` holds one SQL
statement, and optionally a declaration between `+++` fences naming it and sorting its
answer:

```
+++
name = "Who is still missing"
sort = "-cr"
+++
SELECT note, value AS cr FROM props WHERE key = 'cr'
```

`:query` — or **Run a saved query** in the palette — lists the vault's `.shq` files and
answers in the same surface: the columns once, then one row per answer. A row whose first
cell names a note in the vault *is* that note, so a saved query is a door and not a
printout; a row that names no note stays a row, which is how a query over a
half-populated campaign shows its plot holes instead of offering dead clicks. An answer of
nothing says "no note answers this" and a query that fails says why in the database's own
words, because "zero" and "I could not look" are different answers. A long answer is cut
at 200 rows and says how much was cut.

The statement runs against the vault index on a read-only connection, so it cannot write —
the connection refuses, which is a different kind of promise than filtering what you are
allowed to type. A body that is not a question (`UPDATE`, `PRAGMA`, or a second statement
after a `;`) is refused before it runs: not because it could do damage, but because a note
that quietly runs two statements answers a different question than the one you wrote.

Query notes are files the author owns: they appear in the file tree and open in the editor
like any other file. They are not in quick-open, which stays a list of notes.
`![[my-query]]` embeds one in a note: the row that asked for it grows a badge and the
answer's rows hang under it, a row naming a note is that note, and the embed asserts a
link to the `.shq`, so the index and the graph know the note asked for it. If the `.shq` is
open in a tab with unsaved edits, the embed answers with the program in that tab, and the
answer is re-run when the program or the index moves rather than on every keystroke.

`:generate hooks [name]` writes a saved query's answer into a new note: the query is named
by the stem of its `.shq` file, the note name defaults to the query's declared name, and
the answer arrives as a markdown table under a `generated-from:` / `generated-on:`
frontmatter block you can see and edit. The table is buffer work, not a written artifact —
the dirty dot shows, one `u` takes the whole generation back, and autosave saves it like
any other edit. A name already taken is refused, not overwritten; a query that answers
nothing writes nothing.

## The GM screen and session notes

`:gm-screen` — or **Open the GM screen in a side pane** in the palette — opens your GM
screen: the note that declares itself with `type: gm-screen` in its frontmatter. There is
no name to configure; the declaration is the finding rule. If the vault has no screen
yet, the command starts one (`GM Screen.md`) with the declaration in place and the
pattern written out: each `![[query]]` line on the screen asks a saved query and draws
its answer under itself, and the answers refresh as the vault changes. The screen opens
pinned in a new pane to the right, and the keyboard stays in the note you were reading —
the screen is for looking at.

`:session 12` opens session 12 of the campaign, and starts it if the folder does not
have it: `sessions/Session 12.md` (the folder is `[gm] session_folder`), born with the
spine props — `session: 12`, plus `campaign:` when `[gm] campaign` names one — so a
saved query can read the spine: the story so far is a query over the session notes, and
the party ledger is the same query read from the other end. A bare `:session` opens the
highest-numbered session in the folder; with none, it says so and points at `:session 1`.
`:session` never rewrites a session note that exists — the props are yours.

## Random draws

`:random` draws one note out of the vault — the vault structure is the table, and a
tagged folder of notes replaces a hand-written d100 list. The filter is the same
operator grammar the search uses: `:random tag:hook`, `:random type:monster prop:cr<=5`,
`tag:` `path:` `link:` `prop:` and `modified:` AND together. A bare `:random` offers the
whole vault. The pick opens in the pane with the keyboard like any other opening, and the
status line says what it drew and how big the pool was.

A note can tilt the draw with a `weight:` property: `weight: 3` makes it three times as
likely, `weight: 0` keeps it out of the pool until you change it, and a `weight:` that is
not a number still draws at 1 — the receipt names it, because a typo in a weight should
be seen. Nothing matches means no draw and one honest sentence; the draw never quietly
falls back to something else.

## The combat log

A session note's fight log is a table, not prose (ruled 2026-11-08): one row per event,
columns `Who | What | Amount | Round`. The point is the Amount cell: it holds an `!r`
roll with its result written back — `!r 1d8+3 → 9 [6, +3]` — the same annotated roll
`:roll` writes on its own line, sitting in a cell. `:roll` works inside the cell too:
put the caret on it and the result writes back in place, pipes and padding intact. The
indexer reads rolls inside table cells exactly like rolls on lines, so the log is
queryable: a saved query can answer
"every roll, newest first" or "damage per session, most first" over the whole campaign
without parsing a sentence. Prose damage logs are refused as a convention because a
rollup parsed out of prose answers *wrong forever*; a table simply answers nothing until
you fill it.

`:table 4` inserts the skeleton at the caret. The demo vault plays this out:
`notes/Session 1.md` holds a filled log, and the queries **Combat log** and **Damage by
session** answer over it. There is no combat-log mode — no keymap context, no active
row, no renderer that knows what the columns mean. It is a table with a convention, and
the queries are the feature.

## Inserting blocks

Three verbs put markdown skeleton at the caret, each as one ordinary undoable edit:

`:callout [type]` inserts a callout box — `> [!note] ` by default, the caret left on the
title so you can name it, and an empty `> ` body line under. The type is one word of
letters, digits, `-` and `_`; anything that could break out of the header is refused.

`:table [cols]` inserts a header row, a separator, and two empty rows — three columns by
default, up to twelve — with the caret in the first cell, ready to name the first column.

`:props` on a note with no frontmatter writes an empty `---` block at the note head first
— that is exactly when the properties view has nothing to show, and the block is where
the properties would go — and then reads the properties as usual. A note that already has
frontmatter is not touched, and your caret moves with the text, not to the block.

## Spelling and grammar

A language server (`harper-ls --stdio` by default, named by `[spellcheck]` in
`config.toml`) reads the note. What it finds is drawn as wavy underlines and
counted in the status bar. `K`, or resting the pointer on a marked word, opens a popup
over the note with the complaint and the fixes it offers. One popup at a time, anchored to
its line, ended by `escape`, by choosing a row, or by the pointer walking away from it, off
its top or bottom or out past its side. The
way down from the marked word stays inside that area even when the popup is
clamped to the text column and the word is beside it. `:harper off` / `:harper on` switch it without a
restart. A server that is not installed simply means nothing gets underlined.

What gets underlined is prose, and only prose. The checker stays off a properties
block, a callout's `[!type]` header, a `!p` dice line, a `[[link]]` or `![[embed]]`
(both halves of an aliased one), a `#tag`, and a trailing `^blockid`: a note name, a
tag and an id are things the app indexes rather than sentences it reads, and the
checker has no standing over how you spell them. Each of those spans comes from the
same scanner the rest of the app uses for that construct, so the underlines cannot
start disagreeing with the sidebar or the index about what counts as markup. A note
that only leans on one of those edges stays, because part of what it covers is prose.

The underlines also stay while the checker thinks. It is debounced, so after an edit
the previous notes remain until the new ones land, rather than the note going blank
and refilling — which reads as the filter switching on and off. They are one keystroke
out of date, not wrong, and the next answer replaces them wholesale.

## Reading with less noise

- `space l` — **live**: the syntax of a row you are not on is hidden.
- `space p` — **preview**: fully rendered, read-only.
- `space r` — **raw**: the file exactly as it is on disk.
- `space d` — **focus mode**: everything but the block the caret is in fades to a
  floor (a three-step ramp, so the rest of the note goes quiet rather than away).
  `:focus block` or `:focus section` decides how much is lit.
- `:typewriter on` — keeps the caret's line near the middle of the window.

Focus mode and typewriter are state you chose in a window, not config keys: they
wait in the session file for the next one.
