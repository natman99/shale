# Shale

Shale is an obsidian-style markdown editor with extra developer focused features. Shale is built with GPUI in Rust

## Goals

- [x] "Live preview" (obsidian-style) Markdown editor with vim binding support
- [x] File tree and interface
- [x] Wiki-links
- [x] MCP server (stdio first pass; two-mode HTTP+stdio design in roadmap P2.3)
- [x] Spellcheck and grammar checking using HarperLS. Support for custom language servers.
- [ ] Near-perfect compatibility with Obsidian vaults
- [x] Image support in notes using Obsidian style
- [x] Theming support and support for custom themes. Include light and dark themes. The visual grammar built on top of them (roles, spacing, state, elevation, motion, glyphs, microcopy) is ruled and written in `design-language.md` (graph track, 2026-11-03; its §16 lists the roadmap hooks, which landed 2026-11-03 — thread 44).
- [ ] Graph view (planned: graph-view-plan.md + roadmap P3)
- [ ] Pdf export notes
- [x] Tabs (roadmap P3.1)
- [x] Tiling split view (like Obsidian) (roadmap P3.2: the tree, the `ctrl-w` alphabet, and `ctrl-w >`/`<` to resize the pane in hand)
- [x] Remember the workspace between sessions: the open note with its cursor and scroll, which folders are expanded in the tree, the note's view, the jump chain, and the tabs and panes — every pane's tabs, the tree over them and where the divider was — and the vault's recent notes (roadmap P1.8, in `.shale/session.json`)
- [x] Command pallette (vim `:` and Vscode's `ctrl+shift+p` to open. Vim version supports vim features like `s/x/x` replacement. Fuzzy search for commands) — palette, `:` line, and fuzzy all done; the `s/x/x`-style ex features are not (see roadmap P2.7)
- [x] Note search and full vault search (command pallette, vim `/`) — vault search done (`ctrl-shift-f`); in-buffer `/` done (roadmap P0.5)
- [ ] Templates: save standard notes as templates to be copied in to other notes with a command. Also add a gui picker.
- [x] "Raw" mode (disables syntax highlighting and markdown rendering) — done (roadmap P0.6) as one of the note's three views: `:raw`, `:live`, `:preview`. Preview mode (rendered all the way down, read-only) landed with it.
- [ ] "Database" tables (Obsidian bases) see below

- Config files in TOML
- Assure any code you reference or copy from online has a commercial permissible licensing
- Write unit tests
- Regularly commit to a local git repo. You don't need to publish it. Don't override the user's global config, make a local override for a user for yourself.
- Expand this plan and goals as needed.
- Assure **proper** support for manipulating tables with vim bindings. No unexpected skipping or jumping around when manipulating tables. Ask the user for expected behavior when designing this.
- Tree-sitter powered code highlighting for code blocks.
- Full keyboard support if at all possible. 98% of the app should not require mouse usage. Mouse in the settings menu is fine.
- Indexing for quick wiki-link look up and resolving.
- Use GPUI's testing framework for headless testing of the app when possible.
- Use `gd` for follow the wiki link under the cursor, `gD` to create in the base vault directory if it doesn't exist.
  *(Ruled 2026-11-05: `gD` creates the note **beside** the one in hand, not at the vault root — a link written from a folder is meant to live in that folder. A verbatim path in the link is still honoured exactly. See §Current status.)*
- Follow the chain of links, opened files, jumps, and edits, `ctrl+o`/`ctrl+i` should properly navigate along the chain like neovim and vim.
- Preview mode that will support more advanced markdown rendering, and will not have editing.
- Markdown tasks should support mouse clicks to check, and a "partly complete" icon for `[/]` in preview mode. 
- Fuzzy search for the file picker

Gui pickers should have a search bar with fuzzy search, but arrow keys + enter can select options manually, or the mouse can. The same picker logic and UI should be reused for the command pallette and commands as much as possible to provide a consistent experience.

## Non-Goals

- Plugins

### Identity (binding, adopted 2026-10-29 from the external Grok-chat review)

**Positioning:** Shale is the local markdown workbench that makes agent
collaboration auditable and the history of a vault visible. Keyboard-first,
pure Rust, the vault is the single source of truth, and the LLM is a
first-class, auditable collaborator.

**The failure test:** if users describe Shale as "Obsidian but in Rust with
vim," the identity has failed. Every feature decision should be checkable
against the ranked axes below.

**Ranked identity axes:**

1. **Agent-native by construction** — provenance on every write, pending-edit
   review that survives kills, scoped profiles, two-mode MCP, and the agent
   seeing the same jump chain / selection / open tabs the human sees. This is
   the primary differentiator, not an add-on.
2. **Custom renderer as advantage, not liability** — editable transclusion,
   secret blocks that stay plain Markdown, focus dimming sharing the alpha
   machinery with search illumination, dice that write results back into the
   source, initiative as a mode over a plain table, render-only graph
   features that respect the idle contract.
3. **Vim as a complete environment** — markdown text objects, marks + jump
   chain, vault-wide ex commands with preview, an outliner that stays plain
   Markdown, and one command registry that palette, ex, macros, and MCP all
   speak.
4. **Local, honest, quiet** — notes are the source of truth, the DB is a
   cache, the sim sleeps, the idle contract is measured, no sync, no mobile,
   no plugin marketplace.
5. **Domain depth over general breadth** — the TTRPG toolkit is the flagship
   vertical proving props + DB + graph + renderer support deep use without a
   plugin system.

**What Shale is not:** a Canvas/whiteboard, mobile, sync, a plugin host (MCP
is the extension surface), a full Obsidian-parity chase, an Electron app with
a vim layer, or a built-in AI agent (a first-party MCP *client* companion may
come; an agent runtime inside the binary may not).

**Naming (ruled 2026-10-29):** keep **Shale**. Correction for the record:
shale is *sedimentary*, not volcanic — the metaphor is layered knowledge
compressed under pressure, splitting along planes into readable strata. That
is the story; the "volcanic sibling of Obsidian" framing is factually wrong
and should not be repeated publicly. The external check found no standalone
"Shale" trademark registered in the software/notes space and `shale.md` as a
public-facing form would be cleaner — **unverified, re-check with a real
search before any public launch.**

### Tech Stack

Keep as much in Rust as possible, no bindings external libraries. Update the
tech stack as needed. **Ruled exceptions (2026-10-28):** bundled build-time C
dependencies are fine where they're the right tool — **SQLite** (`rusqlite`,
for the vault DB) and **tree-sitter** (code-block highlighting, developer-
friendly feature wanted). The rule still stands against runtime-linked system
libraries and FFI-heavy deps. **2026-10-31:** `libc` + `signal-hook-registry`
(P1.5's termination signals) were judged inside the rule — pure Rust over the
libc every Linux process already links, and both were already in the tree
through gpui's own Linux backend, so they add no code to the binary.

- Tokio for async
- GPUI for UI — **from Zed's repo, tag `v1.25.3`** (`gpui` + `gpui_platform`
  with `wayland`/`x11`/`font-kit`). crates.io `gpui` 0.2.2 is an older tree whose
  Wayland backend stalls its frame/present loop, so the window never updates on
  compositors like niri; the `gpui_linux` crate at this tag has the rewritten
  frame-loop state machine and works. Apache-2.0 (commercially fine).
  On Linux the renderer is wgpu (Vulkan), so a Vulkan driver is required.
- Serde for file parsing
- You may want to use GPUI kit, a components library for GPUI. Evaluate if it's useful before using.
  https://gpui-kit.com/
  Note (evaluated): gpui-kit's crates (`gpui-pre`, `gpui-base`) are a **fork of
  gpui**, so they cannot be mixed with Zed's gpui — a component library would
  have to be built on our own elements. Don't re-litigate this without checking
  the dependency tree.

### MCP

Shale has an MCP server with support for reading, writing, and searching vaults. The MCP server should _either_ be a separate binary which shares core functionality with a `core` crate in the project, or if speed will be acceptable use the main binary.

If the app is open it should inform the user when the MCP is used to edit files and what files were changed. Make a toasts feature that will appear in the corner. Toasts always disappear after a few seconds. The timer on that can pause if the app isn't focused.

**MCP operational rules (binding, adopted 2026-10-29 from the external review):**

- **Probe before live tools.** The standalone `shale-mcp` never trusts the
  `.shale` lockfile blindly (PID reuse is real): before offering any live
  tool it probes the in-app HTTP endpoint; if unreachable it serves
  vault+DB tools only and says so explicitly ("live tools unavailable").
  Never leave an agent half-connected.
- **`shale://status` resource** — `{app_running, live_tools: […]}` so an
  agent can adapt mid-session when the app opens or closes. Tool-list
  notifications are a nice-to-have; the pollable status check is the
  contract.
- **Live tools queue behind modal overlays.** An agent's `open_note`/jump/
  selection tools never punch through a picker, prompt, or review flow that
  has focus — they respect keymap context and overlay ownership, and live
  tools are never a bypass of the pending-edit review path.
- **Profiles enforced server-side.** Tool allowlists are never trusted from
  the client; `deny` globs beat `write` globs; every MCP path goes through
  the same `Vault` normalization/confinement as the app's own file code —
  no fresh path logic in MCP handlers.
- **Resources for stable context, tools for mutations.** The generated
  command reference (P2.2), DB schema, pending-edit list, and capabilities
  are MCP *resources* (host-pulled, no tool-call cost); anything that
  mutates is a *tool*.
- **As built (P2.3, 2026-11-01).** Both halves and the probe exist: `shale_core::live`
  is the shared contract, the app serves the window over loopback behind a token, and
  `shale-mcp` proxies it and serves `shale://status` and `shale://commands`. The live
  tools are **read-only** until the review path exists (P2.5), and the DB tools and
  profiles are P2.4. Thread 30 in Open threads has the decisions and the reasons.
- **As built (P2.4, the same day).** Profiles exist and are enforced in `shale-mcp`:
  `[mcp.profile."name"]` with `read`/`write`/`deny` path patterns and a `tools`
  allowlist, chosen by `--profile`, server-side only, `deny` winning over both other
  lists, and the same `Vault` confinement underneath. `shale://access` reports the
  scope, and the live surface withholds a note name the scope may not read. What is
  **not** built: `review = true` refuses writes rather than queueing them (P2.5), and
  there is no per-connection selection yet — one process, one scope, so which profile
  touched what is P2.8's presence work. Thread 31 in Open threads.
- **As built (P2.5a, the same day).** `review = true` no longer refuses: `write_note`
  diffs the proposal against the note **on disk**, and `shale_core::pending::write`
  puts it in `<vault>/.shale/pending-edits/<epoch>-<profile>-<tool>-<hex>.toml`
  atomically, returning the id in the tool result. Two tools were added: `pending_edits`
  (read-only, scoped to the calling profile's own proposals, each hunk marked
  `pending` or `stale` against the note as it is now) and `retract_pending` (an agent
  may take **its own** proposals out; a hostile id is refused, and accept is the
  user's alone). The app reads the same files and offers them in a review strip; the
  queue is **not** in the DB — the files are the source of truth, and no table was
  added, so `pending_edits` and the strip both answer from disk. What is **not** built:
  the inline phantom-region overlay (P2.5b), per-connection selection, and any
  provenance badge saying which profile wrote what (P2.8). Thread 32 in Open threads.
- **As built (2026-11-30): the tool list announces itself.** `initialize` advertises
  `tools.listChanged`, and `crates/mcp/src/watch.rs` polls the same probe `tools/list`
  consults and sends `notifications/tools/list_changed` on each **edge** — a window
  opening or closing — never before the handshake. The request loop and the watcher
  share one stdout writer (a channel drained by a writer thread), so a notification can
  never interleave with a response mid-message. This was the "nice-to-have" in the rules
  above, and it is the only thing that fixes the failure mode a client actually meets: a
  client that lists once at connect keeps the list it froze there, so an agent whose
  session started before the window opened never sees `live_*` at all, however long it
  waits. `shale://status` stays the pollable contract for anything that prefers asking.
  Fixed the same day: a `read_note` miss answers `no such note: <vault-relative>` as a
  tool `isError` rather than a JSON-RPC failure carrying the machine's absolute path —
  the old sentence named neither the miss nor the name to fix.

### Graph View

The graph view needs to have filter options to hide and show nodes. It should have the option to color nodes based on tags. I want the ability to sort into "constellations" based on the subfolder the note rests in. Add the option to filter a parent folder to then have the constellations be its children. Add 3d and 2d graph views. Graph should have the option to be static, where each note gets it's position from some sort of stable and fast method, and a dynamic physics based graph like Obsidian has. Make sure to handle duplicate note names and other weird edge cases.

Add a "heatmap" option which shows the notes that are edited and visited the most. Track these in the local DB.

Example of constellations:
vault /
child 1/
pie/
cake/
child 2/
child 2 1/
child 2 2/
note.md
note2.md
When the constellation filter is set to child 1 it's children, `pie/` and `cake/` should be shown as separate filtered areas.

Also add the ability to have nested constellations shown.

#### Graph animation & idling rules

The full design (with verified gpui file:line references) is in `graph-view-plan.md`; these are the binding rules:

- **No frame unless dirty.** gpui only draws when the scene is dirty (`should_draw = invalidator.is_dirty() || force_render`, `gpui/src/window.rs:1884`). Never `cx.notify()` from a bare timer. Every continuous animation must be the thing that marks dirty, and must stop marking it when it has nothing to animate.
- **The physics sim sleeps.** It runs at a fixed timestep while the graph tab is open, alpha decays to a settle threshold, then it stops notifying the UI. Vault edits, filter changes, and node drags re-heat it. The sim runs on a background thread and never touches `App`; positions ship to the UI thread via a channel.
- **All continuous animation pauses when the window is not focused.** Use `window.is_active(cx)` + the window activation observers. On deactivate: freeze the ambient-drift clock, stop shipping sim positions to the UI (the sim may keep ticking off-thread), let MCP edit ripples expire without drawing, pause orbit rotation, pause toast timers. On activate: resume. Keep one shared "window active" flag in the workspace that the graph and toasts both subscribe to. (gpui's built-in inactive-window 30 fps throttle is not enough — our animations keep the scene dirty.)
- **Ambient drift is the only opt-in continuous frame source** (`[graph] drift` in config, off on the performance preset). With drift off and the sim settled, Shale must draw zero frames while idle.
- **Platform frame loops differ — don't fight them in app code.** Wayland (`gpui_linux`) parks on a `wl_callback` when idle: true 0% CPU. Windows (`gpui_windows`) has a `VSyncProvider` thread that `DwmFlush()`es and invalidates every visible window each refresh; a settled idle window still takes a ~60 Hz wakeup + dirty-check (sub-1% CPU, no scene rebuild, no present). Minimized windows are skipped.
- **Verify idle behavior** by watching the `FrameLoop::{Ticking, AwaitingCallback, Scheduled, Parked}` log lines in `gpui_linux`'s `wayland/window.rs` plus `top`/`pidstat` (expect 0.0–0.3% with drift off); ask the user to eyeball the graph tab for unwanted motion.

#### 2D / 3D mode rules (binding, ruled 2026-11-04)

Rationale and the full milestone live in `graph-view-plan.md` (M2); these are the rules a 3D implementation must obey.

- **Mode, not replacement.** The graph tab has a 2D mode and a 3D mode. 2D stays the default and keeps its measured numbers. The mode is **session state** (it rides beside the camera), not config.
- **The sim is seeded and stays seeded.** `SEED` is a fixed constant (`crates/app/src/graph/sim.rs:29`); core's initial placement is a phyllotaxis spiral in 2D and a Fibonacci sphere in 3D, so the same vault lays out byte-identically across launches (core tests `same_seed_gives_the_same_layout` / `..._3d`). **Switching mode must not re-seed or rebuild the layout** — the user turns the same graph, they do not get a new one.
- **Turning a flat layout into a spatial one has to *open* it, at the scale the layout already has.** On a 2D→3D switch the arrangement carries by identity and the new axis comes from the new sim's seeded placement **scaled to the flat layout's own spread** (`z_scale`, `crates/app/src/graph/sim.rs`). Used raw, that seeded depth is a sphere of radius ~10·√n — about a quarter of a settled vault's spread — and a sheet is a near-equilibrium: the in-plane forces balance and there is no z gradient to escape along, so the switch re-heat alone leaves the graph a plane. Measured on the organic fixtures, axis-spread ratio after a switch: **0.18 (100) / 0.41 (1k)** raw against **0.69 / 0.96** scaled; a layout born in 3D measures 0.75 / 0.62. Pinned by `turning_the_graph_opens_the_third_axis`.
- **The camera memory is orientation, not position.** The session stores the mode and yaw/pitch; pan and zoom are re-derived by `Cam3::fit` on the current layout. A remembered pan/zoom in 3D can point at empty sky once the layout re-heats or the vault grows, and a remembered pitch near the ±85° clamp reads as a flat line.
- **A restored camera is the user's, and stays** (ruled again while M2a landed — this replaces the draft rule "a camera that shows nothing falls back to fit"). The layout is seeded and deterministic, so a restored view that misses the graph is almost always a view the user chose before closing; reframing it under them would fight a deliberate pan. The 3D case the draft rule was written for cannot arise: the session keeps only the angle and the framing is always re-fitted, so a restored 3D view is on the graph by construction. `f` is the recovery key, and it keeps the angle.
- **The eye lives outside the cloud.** `Cam3::fit` derives `dist` from the layout's bounding radius (`FIT_DIST = 3.5×`, clamped into the dolly band) before it frames anything — a constant camera distance is not a framing. Framing a 7,000-unit layout from a fixed 2,200 units leaves most of the notes **behind** the camera plane, where the near clamp flattens them onto it and magnifies them ~40×: the user is inside the graph, surrounded by giant overlapping nodes, and no pan gets them out. Pinned by core's `fit_keeps_the_eye_outside_the_cloud`.
- **The wheel means the same thing in both spaces: magnify, anchored at the cursor.** The projected space's travel is `ctrl` + wheel (`Cam3::dolly_by`, clamped to 1.6–14× the cloud's radius, so the eye can never cross into the cloud). The first live cut put the dolly on the bare wheel and the user called it a fisheye — perspective changing under a zoom reads as distortion, not travel — and a gesture that changes meaning when the mode changes is a gesture that has to be relearned. Pinned by `the_projected_wheel_magnifies_and_ctrl_travels`.
- **A drag grabs the world and turns it with the pointer** (`Cam3::orbit_by`): drag right, the face you are holding travels right. Yaw is negated and pitch is not, because screen y points the other way. Pinned by `a_drag_turns_the_world_with_the_pointer`.
- **Orbit is 0.0025 rad per pixel of drag** — a sweep across a pane turns the world about 80°. The first cut at 0.006 was reported unusable on a live window, and the sensitivity complaint was mostly the fisheye above amplifying every degree.

- **Painter's algorithm, v1 approximation.** Nodes sort far→near by `Projected::view_z`, with radius and alpha scaled by `Projected::scale`. Links stay in their own layer **under** the nodes rather than interleaving with them by depth: gpui orders primitives inside one layer by *kind*, so interleaving would undo the one-layer-per-phase batching win (PROJECT.md thread 43).
- **The settled-frame cache is keyed on the camera.** Rotating invalidates the replayed link batch; a still camera does not pay the rebuild.
- **The hit-test grid is built from the projected bounds**, never the layout bounds — otherwise the miss-a-node-on-the-bounding-box-edge bug (thread 38) returns in a new costume. Hit test = project, then `Grid` over the projected points with radii scaled by `Projected::scale`.
- **Exit gate:** the 2D numbers in thread 43 must not move, and the 3D frame is benched (`crates/app/src/tests/graph/paint_bench.rs`) and idle-park-checked before the mode is called done.

#### Label rules (binding, ruled 2026-11-04)

- **The budget is per space.** The flat view names at most `LABEL_CAP` (300), ramped by zoom down to a quarter of that; the projected view names at most `LABEL_CAP_3D` (120), flat. Not a performance call — a third axis seen from outside folds depth into the same screen area, so nodes arrive bunched and 300 names in the middle of the cloud is texture, not vocabulary. Both cuts are highest-degree-first; the projected one breaks ties toward the nearer node.
- **Naming is collision-aware, not just capped.** A candidate label is drawn only if its screen box clears every label already placed (by `LABEL_PAD`, 3 px); the cap is a ceiling, not the mechanism. In a bunched cloud every eligible node sits in the same band, so a budget of 120 names 120 overlapping words and the picture reads as texture — naming what *fits* is what keeps it readable. Highest degree is placed first, and **the hover is placed before all of them** so it keeps its space rather than losing it to a hub measured earlier. Pinned by `a_label_that_would_land_on_another_is_skipped`. (3D for now; the flat view is still cap-and-ramp only, and moving it is a measured decision, not a silent one.)
- **Placement has hysteresis.** The nodes named last frame take first claim on the space, in the order they were named (`remembered_first`, memory in `GraphView::label_memory`); the ranking still decides among newcomers and a remembered label still has to fit. Greedy placement without that memory contests the same real estate afresh every tick, so two labels a few px apart trade the spot back and forth and the picture **pops** while the graph is warm. Pinned by `the_labels_named_last_frame_keep_first_claim`.
- **The hovered node is always named, in both spaces.** The budget decides which nodes the *frame* names; the hover is an answer to a question, not part of the texture, so it joins the set rather than replacing a member — and it survives the 2D zoom fade and the 3D dot-size gate alike. A ring around an unnamed dot is a question with no answer. Pinned by `chosen_labels` (2D), `the_hovered_node_is_always_named` and `a_hovered_node_below_the_size_gate_is_still_named` (3D).

#### Local graph rules (binding, ruled 2026-11-04, roadmap M2b)

- **The local graph is a filter dimension, not a view mode.** `GraphFilter::local` (`LocalScope { center, depth }`) sits beside `folder` in core's `apply`, so it composes with the search line, the kind toggles and the folder scope, and the flat and projected spaces get it for free. A separate "local graph tab" would have to re-decide every one of those interactions.
- **The BFS walks the vault as it is.** It reaches through nodes the kind filters are about to hide, because "two hops away" is a fact about the links rather than about what is on screen; the kind and search filters then cut inside the neighbourhood.
- **The centre is the window's, and the picture follows it.** The centre is the most recently shown note in the active pane (`Pane::note_mru`) — the note the user was reading when they turned the vault into a neighbourhood — and moving to another note moves the neighbourhood with it. The **depth** is session state (`GraphFilterSeat::local`); the **centre is never stored**, because a remembered centre can be a note the user deleted on the way out.
- **Depth is 1–5 (`LOCAL_DEPTH_MAX`), default 2, clamped in the app.** Five is the point where "neighbourhood" stops being a word on a hub note; two reads as a picture where one reads as a list. `:graph-local 0` and `:graph-global` are the whole vault.
- **A workspace→view write from tab plumbing is deferred one frame.** `graph_local_follow` runs from `mark_note_mru`, and a tab is very often activated *by the graph view itself* (a node click opens its note), so the view is already borrowed when it lands — `refresh_graph` writing to it there is a gpui double-borrow panic. The follow re-arms through a one-frame task holding a weak handle. Pinned by `the_local_graph_follows_the_note_being_read`.

#### The centre mark (binding, ruled 2026-11-04)

- **A neighbourhood names its centre.** When the graph is local, the node standing for the note the window is showing gets a halo of its own and a label the budget cannot cut, in **both** spaces. A local graph that does not say which dot it is local *to* makes the user find the note they were just reading by its shape.
- **The mark is a lookup by path, never a remembered slot.** An index rebuild hands back a different slot order under the same path; the halo has to follow the note, not the number.
- **The centre shares the hover's colour and differs by size** (`CENTRE_RING_PX` wider). Both marks mean "the note in question"; size is what keeps the pointer's answer and the window's answer apart when they land on different dots.

#### The camera drift (binding, ruled 2026-11-04)

- **A neighbourhood that changes size moves the camera.** Every forced camera movement glides: a depth step, a re-centre, a filter toggle, a follow. The lean is toward the **note**, not the whole vault: the framing is of the neighbourhood the frame now holds, whose middle the centre note is at by construction.
- **`f` is the exception and stays a snap.** The user ruled it: the fit key is a recovery move, and stacking an animation on the mode-switch turn (which is already motion) would be motion for its own sake.
- **No glide on the 2↔3 switch.** Turning the graph is itself the movement; the camera does not also slide.
- **Frame-paced, never timer-paced.** The drift is a chain of `on_next_frame` callbacks, one step per drawn frame, with the camera moved *before* the frame is laid out and painted. A wall-clock timer was the first attempt and it was wrong twice: ticks landed between frames, in frames, or not at all, which read as stutter, and it stepped the camera out of step with the layout's beat, which read as vibration.
- **A critically damped spring at ω = 12 rad/s, integrated in closed form.** Stepping it (`v += a·dt`) overshoots at this stiffness — the camera passes the framing and comes back. The closed form cannot: from rest its displacement keeps its sign for every t. Zoom and eye distance are sprung in **log** space, because they are multipliers and a linear spring makes travelling in feel different from travelling out.
- **The target is smoothed (τ = 0.15 s) and starts at the camera.** The framing is re-derived from the frame as it currently stands on every step — a neighbourhood that has just been widened is still spreading out under the forces, and a framing taken once at the start frames a graph that no longer exists. Seeding the smoothed target with that framing instead of with the camera puts the target a whole move ahead on frame one, and the camera then travels to where the target *was* and comes back.
- **In the projected view the eye distance is the one thing that is sprung.** Zoom and pan are not sprung there at all: they are fitted at the distance the eye has actually reached, from the content's extent at that distance. A node's drawn size is zoom × the perspective factor at its depth, so springing the two independently puts two drivers of the same number in opposition — measured on a 61-note hub, the picture shrank 42 % across one widening while the hub's own dot *grew* 4.5 %. That is the "dots pulsate as the camera moves" report.
- **The framing may lag a shrink; it may never lag a growth.** The smoothing is there for jitter, and a widened neighbourhood is not jitter — it is a step the user asked for. Held symmetrically, the picture balloons before it settles: 25 % past its starting size with one spring, 36 % with the old two-spring design, and out-and-back on screen is exactly what "the camera zooms in before it zooming out" describes. So the smoothed extent is unioned with the content's extent each step: pulling in late is invisible, overflowing the frame is not.
- **A dead zone, and no snap at the end.** 1 px of pan, 0.5 % of zoom and distance. The spring converges inside it and stops; the final position is allowed to be slightly off, because the user chose smoothness over arriving exactly.
- **The drift has to end.** "Settled" is the dead zone holding for 3 consecutive frames, and stopping the re-arm is what returns the window to idle — a re-arming frame callback that never stops is a window that never stops painting. A 240-frame cap backs that up against a layout that never rests.
- **Any camera input from the user ends it.** A press, a wheel, a zoom or pan key, `f`. The view stops moving itself the moment they touch it.
- **The drift never takes the angle away.** It springs pan/zoom/distance and leaves yaw/pitch alone — the same contract as `f` in the projected view.

#### Node size in the projected view (binding, ruled 2026-11-04)

- **Positions are fully perspective; dot sizes are not.** A node's screen position uses the perspective factor at its depth in full, but its drawn radius uses a damped version (`PERSP_SIZE = 0.4` of the way from flat to full). Full perspective makes a node's dot change size faster than the eye can follow while the camera travels, which reads as the dots breathing. Positions keep their depth cue; sizes stop fighting it.
- **The halo's ring is a fraction of the node, never a fixed width.** `ring_px = max(RING_PX, radius × 0.25)`. A fixed-pixel ring is a *different mark* at different zooms — most of the node on a 5 px dot, a hairline on a 20 px one — which is what made the centre mark look out of step with the node it marks. The ring is drawn from the same projection, the same frame, the same radius as the dot; it cannot separate from it, and it does not need to.

#### The projection is a snapshot (binding, 2026-11-05)

- **A projection answers about the picture it made, and about nothing else.** `proj::Projection` holds the nodes of the graph as it was when it was built, and its slots are that graph's slots. The frame the view holds can be bigger, smaller, or a different neighbourhood — which is what a pointer event meets when it lands between a widened frame arriving and that frame being painted. So every question a projection is asked walks its own `projected` (guarded by `radius`/`screen`/`view_z`), never the frame's node count; and `store_frame` drops the projection when the node count changes, alongside the hover/selection/drag it already cleared, because slot 3 of a two-hop neighbourhood is not slot 3 of a four-hop one.
- **The crash this rule exists for:** `index out of bounds: the len is 12 but the index is 12` at `graph/proj.rs`, from pressing `]` in the projected view and moving the mouse before the next paint. `Projection::node_at` sized its hit bound by walking `frame.nodes` and indexing `self.projected[slot]`. Reproduced headlessly by holding a 61-node frame in front of a 2-node projection (`a_projection_only_ever_answers_about_the_picture_it_made`); the event-level race cannot be reproduced in gpui's harness, because a simulated keystroke paints.

#### The live channel is kept current by drawing (binding, 2026-11-05)

- **A window publishes its live snapshot on the frame that changed it, not on a beat.** The 250 ms refresh cost four wakeups a second at rest to learn that nobody had moved. `Workspace::render` publishes when the app's active window draws — or any window, when none is active: an unfocused app, a test context — so the answer is fresher on every visible change and costs nothing at rest, because an idle window draws nothing (measured: 0 renders over 15 s idle). `tests::live::the_answer_follows_what_the_window_draws` holds both halves, including "nothing republished while the window sat still", read through the `live_publishes` count because `updated_at` is epoch seconds and too coarse to show it.
- **A thread that must be able to be told to stop is woken, not polled.** The accept loop slept 50 ms between nonblocking accepts: twenty wakes a second, 239 of them in 12 s, every one finding no client. It blocks in `accept` now, and `stop()` wakes it by connecting to its own port; the loop checks the stop flag before it looks at the connection, so the wake-up connection is closed unanswered. `stop` waits on a channel with a 2 s timeout rather than joining, so a listener that never wakes is a warning at shutdown instead of a window that will not close (measured: graceful exit in 535 ms). Connections are still served one at a time, inline, as they were: a second client has always waited for the first, bounded by `REQUEST_TIMEOUT`.
- **The idle budget, measured** (one window, 1k-note vault, no interaction, `/proc` sampling): 11.3 → 7.2 wakeups/s, `accept4` + `clock_nanosleep` 40/s → 0, futex 54/s → 35/s, ~520 → ~424 syscalls/s. CPU is unchanged at ~0.55% because the vault walk dominates it. What is left at rest is the walk (1.3/s), the queue poll (1/s) and gpui re-arming timer fds.

#### Pointer grammar (binding, ruled 2026-11-04)

- **A press is not a grab.** A node is pinned and moved only after the pointer has travelled past `CLICK_SLOP`; below it the same press is a click and opens the note. **One threshold decides both halves**, so the click and the drag can never disagree about where the line is.
- **A drag begins at the node's own position, not the pointer's.** Pinning at the pointer is what made an unsteady click throw the layout around — worst in the projected view, where the world point under the cursor at the node's depth has nothing to do with the node.

### Database 
Persist metadata about notes to a local sqlite DB. This, along with other vault metadata, should be kept in a `.shale` directory in the vault. Store modification and creation date, tags, names, and whatever else is relevant as the project continues. When Obsidian properties are added, these should be stored as well. Use incremental updating of the DB. When the app is launched, a background thread should go and check for modified files that weren't persisted (due to an external editor, etc) and update the vault in the background. This background thread should then end and further updates will be done as notes are updated.

The DB should track the number of times notes are opened/edited (debounced to avoid overlapping consecutive edits).

The user will be able to write in line SQL queries (heavily sanitized, read only) that will then be used to create in line rendered tables based on vault contents. Query results should be cached when possible. For now, modifying information in these tables is not required. Just list the matching notes and data with the option to go to the note like wikilinks.

These are equivalent to Obsidian bases, which allow dynamically updating views into vault contents based on tags, referenced other notes, referenced by notes, and Obsidian note "properties".

**Note:** The DB remains an extra feature. The plain text notes are the source of truth always. If you need to persist note contents to the DB (for user searching or whatever else) that's okay, but it will never be the primary source of information.

**Single-writer discipline (binding, adopted 2026-10-29):** one dedicated
writer thread owns the SQLite write connection; everyone else (UI, MCP
handlers, the reconciliation thread) sends write requests over a channel
queue. Readers use separate connections (WAL mode). Transactions stay
short — never held across heavy computation or I/O. A background write
that affects visible state posts a message back to the UI thread to
refresh the relevant caches. The shutdown barrier (roadmap P1.5) waits
for in-flight DB work or cancels it cleanly. The standalone `shale-mcp`
uses the same schema and the same atomic note-write discipline when the
app is closed; the startup reconciliation thread picks up the delta on
next launch.

## Current status (updated as the project progresses)

**User-facing docs live in `docs/`** (`README.md` is the index): getting started,
the keymap by context, notes and links, windows/panes/tabs, the graph, the MCP
surface, config and themes, and what Shale writes to disk. `docs/commands.md` is
the generated command table and the only one of them that is not hand-written —
which is why the others point at it instead of re-listing commands. The root
documents (this file, `roadmap.md`, `brainstorm.md`, `design-language.md`,
`PROGRESS.md`) stay the internal record: rulings, plans, and the reasoning a
feature carries. When a feature's user-visible behaviour changes, the `docs/` page
is the thing that goes stale first — check it in the same commit.

Workspace layout:
- `crates/core` (`shale-core`): vault model (path-traversal safe), wiki-link
  extraction/resolution/backlinks, search (`search.rs`: the vault-wide line scan
  behind `ctrl-shift-f`, and `find_all`, the in-note matcher behind `/`), TOML config (`config/`: the settings,
  the file at `<vault>/.shale/config.toml`, the starter Shale writes for a vault
  that has none, the comment-preserving one-line splice writer, and `profile.rs`
  the agent scopes — what a `[mcp.profile."name"]` may read, write, never see, and
  call), the vault
  index (`db/`: `mod.rs` the `Db` handle — one writer thread owning the only
  read-write connection, a channel queue for everyone else's write jobs, separate
  read-only connections under WAL, the shutdown barrier, and `flush()`'s WAL
  checkpoint — `index.rs` keeping the
  index in step with the notes (the startup reconciliation, the watcher's change
  lists, and what each note contributes: words, tags, links and the events worth
  logging), `schema.rs` the tables and the `user_version` stamp, `backup.rs` the
  daily copy rotation in `.shale/backups/` (SQLite's online backup API, run as a
  writer-thread job), `tests.rs` the
  contract), text
  `Buffer` with undo/redo, the vim mode engine, `mdstyle` (the
  presentation-agnostic markdown style scanner, split into `mdstyle/mod.rs` for
  the vocabulary and the line walk, `mdstyle/block.rs` for what a line *is* and
  `mdstyle/inline.rs` for emphasis/links/tags inside it), `mdlayout` (which
  markdown markers live preview hides, and the visible pieces that remain),
  `table` (the table model: cells, cell lookup, row/column editing and moving —
  `table/mod.rs` is the model, `table/edit.rs` the splices), `fold` (the foldable
  regions of a note — a heading and the rows it owns — the closed-fold set keyed
  on heading text, and the per-row display effect of that set), `fuzzy` (the
  subsequence matcher and ranker the pickers use: a score, and the byte ranges of
  the candidate the query consumed), `watch` (the
  vault signature — every path stamped with size and mtime, or just existence for
  a folder — and the added/removed/modified diff built from two of them), `rename`
  (rewriting the wiki-links that point at a note when it is renamed), `atomic` (the
  one temp+rename write every file Shale owns goes through, roadmap P1.5),
  `diff` (the line-level diff primitive agent review is built on, roadmap P2.5a, and
  the apply-or-stale patcher "accept" is: `hunks` turns "the note was this, an agent
  wants it that" into unified-diff hunks carrying three lines of context, `apply`
  puts one back onto whatever the note says now or says it is *stale*, `region` is
  the same verdict as the byte range a live buffer edits by, and `Hunk::shift` moves
  a hunk's recorded position by an exact line count and rewrites its `@@` header —
  engine: the pure-Rust `similar` crate, ruled in by the user 2026-11-01; P4.2's time
  machine reuses this rather than starting fresh),
  `pending` (the queue those proposals live in, roadmap P2.5a: one TOML file per MCP
  write call in `<vault>/.shale/pending-edits/`, named
  `<epoch>-<profile>-<tool>-<hex>.toml`, `[[hunk]]` tables carrying the diff text —
  **the files are the source of truth**, so a corrupt or missing DB loses nothing;
  `list`/`read`/`write`/`remove`, an id that cannot escape the queue, and
  `stale_hunks`/`without_hunk`, which are the strip's whole model of a hunk),
  `glob` (the path patterns an agent profile is written with, roadmap P2.4: a folder
  as a prefix with a separator boundary, `*` inside one path segment, `**` across
  segments, `?` for one character, and an empty pattern that covers nothing),
  `session` (the session file — where the last window stood: open note, cursor
  and scroll, expanded folders, view, focus mode and scope, typewriter, the jump
  chain, and the tabs with the view each was in (a tab's `path` is optional: a tab
  with no path and `graph = true` is the graph tab), plus **every pane's** tabs, the
  tiling tree over them (`leaf` / `split{dir,frac,kids}`) and which pane had the
  keyboard — `.shale/session.json`,
  incremental like the config and written with that same atomic discipline — including
  the vault's **recent notes** there, newest first, capped at 10, one list for every
  window on the vault, recorded by `Sessions::remember_note` from `open_note` so every
  door counts), `note_name` (turning a note's first line, or a name typed at the `:`
  line, into a file name: markdown block markers and filesystem-forbidden characters
  out, 60 characters, never a hidden file, never above the vault), `live` (the **contract** both halves of the live
  MCP channel speak, roadmap P2.3: the `.shale/mcp.lock` record and its read/write/
  remove, the token header, the four endpoint paths, the `Status` shape `shale://status`
  reports, a hand-rolled loopback client and the `probe` that decides whether a port
  is a Shale window, and the strict reply parser that tells one from some other
  program's port), `graph` (roadmap P3 — its progress is
  in `PROGRESS.md`: `index.rs` the `GraphIndex` over a `petgraph` arena, built from
  the vault's notes, attachments, ghosts and tags, with **no parallel edges** (a→b
  and b→a is one edge, flagged bidirectional) and incremental `set_note`/`remove_note`
  — note that **both rebuild the arena, so node indexes are unstable after any
  change**; `sim.rs` the dimension-generic force sim `Sim<const D>` (Barnes-Hut
  θ 0.5, naive under `NAIVE_LIMIT` 256); `geom.rs` the camera with cursor-anchored
  zoom and fit, the spatial grid and Prim's MST; `filter.rs` the filter bitmask;
  `hues.rs` the OKLCH tag hues; `proj.rs` the 3D camera and painter sort), `recent`
  (the vaults the app knows — `$XDG_STATE_HOME/shale/`, newest first, capped at 10: what
  startup opens when no vault is named, and what the switcher lists) and `theme` (the
  colour palette as data: the `Palette` roles and 20 built-in values — Shale's
  `dark`/`light` plus the palettes of seven families, one module per family
  (`theme/catppuccin.rs`, `tokyo_night.rs`, `gruvbox.rs`, `nord.rs`,
  `dracula.rs`, `solarized.rs`, `one.rs`, `rose_pine.rs`) — the
  `<vault>/.shale/themes/<name>.toml` loader and the callout accents derived from
  them). The hexes are upstream's own: Catppuccin's from `palette.json` v1.8.0 of
  https://github.com/catppuccin/palette with the roles filled by its style guide
  (https://github.com/catppuccin/catppuccin/blob/main/docs/style-guide.md), and
  the rest from each family's palette file — Atom's One is defined in HSL rather
  than hex, so `one.rs` evaluates those definitions instead of trusting a port.
  Every one of those upstreams is **MIT**, so the hexes may live in this crate
  under either of its licenses (MIT OR Apache-2.0, ruled 2026-11-08 after being
  left open on 2026-11-05).
  Pure Rust, fully unit tested.
- `crates/app` (`shale` binary): GPUI app (Zed's gpui, tag `v1.25.3`) — file
  tree sidebar, custom line-based editor view with **soft wrap** and vim
  normal/insert/visual modes (hjkl, w/b/e, 0 ^ $ — screen-line aware, gg/G,
  counts on motions and operators, d/c/y + motions, f/t/F/T, iw/aw/ip/ap, x, p/P,
  u undo, i/a/I/A/o/O, v/V, `.` repeat, ctrl-z/ctrl-r/ctrl-y, clipboard, mouse
  click to position), **live markdown styling** (headings, emphasis, code,
  quotes, lists/tasks, tables, tags, links; resolved wiki-links tinted blue,
  unresolved dimmed) with **live preview** hiding the markers of a row the cursor
  is not on, **heading-section folding** (`za`/`zc`/`zo`/`zd`/`zM`/`zR`, or a click
  on the `⋯ n more lines` marker a folded heading carries), and link navigation
  (`gd` — or the older `gx` — on a link in normal mode, ctrl+click; `gD` makes the
  note first when the link resolves to nothing),
  status bar (mode, pending count/operator, dirty flag, path, display row:col),
  **theming** (`appearance.theme` selects a built-in palette — Shale's own `dark`
  and `light` plus 18 family palettes: the four Catppuccin flavours (`latte`,
  `frappe`, `macchiato`, `mocha`, also spelled with a `catppuccin-` prefix),
  Tokyo Night ×3, Gruvbox ×2, Nord, Dracula, Solarized ×2, One ×2 and Rosé Pine
  ×3 — default `mocha` — or a `<vault>/.shale/themes/<name>.toml` file, and
  `appearance.font_size` sizes the text; the theme can also be changed while the
  window is up, by `:theme <name>` or by the palette's *Change the theme*, which
  previews the palette its highlighted row names — `escape` puts the old one back,
  and a theme that is actually chosen is written back to `appearance.theme` so
  the next launch opens in it),
  ctrl+s save (`:w` does the same). Quitting writes a dirty note first, so a `:q`
  cannot lose work — unless autosave is off, where a dirty note is refused and the bar
  says so, because choosing to save by hand means a quit that writes silently is its
  own surprise; `:q!` quits and throws the edits away, and `:wq` writes on purpose.
  With panes, all three close **the pane the command was typed in** and the window goes
  only with the last pane — the shape vim's `:quit` has),
  and a file tree that can create, rename and delete notes and
  folders through a one-line prompt (`prompt.rs`); a rename also rewrites the
  wiki-links that pointed at the old name, in every other note and in the open one
  if it has no unsaved edits. It follows the disk when
  another program changes the vault, and **quick-open** (`space f`, `g f` or
  `:e` in normal mode: a fuzzy list of every note, `j`/`k` to move, `enter` to
  open), **jump back/forward** (`ctrl-o`/`ctrl-i`: the notes the user came from,
  each with the cursor where they left it) and a
  **command palette** (`ctrl-shift-p`) beside vim's **command line** (`:`, which is
  deliberately *not* the palette: one word, matched exactly, and `ex.rs` is its whole
  vocabulary — a word it does not know runs nothing. The words it knows, with their
  arguments, are every row's `:` spelling in the generated table
  (`docs/commands.md`, rewritten by `SHALE_UPDATE_DOCS=1 cargo test -p shale-app`, and a
  test fails when the table and the file disagree — which is why the vocabulary is not
  listed here by hand any more). One **command registry**
  (`command.rs`) is behind both front-ends: 54 rows, each with a stable dotted id
  (`note.save`), a label, the keys that reach it, the `:` words that spell it, how
  its argument is spelled, and the gpui action that runs it. The palette lists the
  rows marked for it, and the command line dispatches the *same* action for every
  command that takes no argument, so `:w`, `ctrl-s` and the palette's *Save the
  note* are one command by id; only the argument forms (`:theme gruvbox`,
  `:focus section`, `:wordcount notes/`) and the composite `:wq` are still acted on
  in `ex`. Both pickers
  *overlay* the note rather than pushing it down, and the note has margins around
  it. `ctrl-w h`/`ctrl-w l` move the keyboard between the sidebar and the note,
  and **vault search** (`ctrl-shift-f`, or `space s`) lists every line that holds what you type,
  opening the note on that line.
  **One Shale, one window per vault** (landed 2026-11-04; the arc has no roadmap item of
  its own — it is the "multi-window arc" in the roadmap's *Where Shale actually stands*):
  the process that
  opens a vault claims it — an exclusive lock on `.shale/lock` (`flock` on unix,
  `LockFileEx` on Windows, both dropped by the OS however the process dies), held
  for the life of
  the process — and a second Shale pointed at the same vault finds the door shut and says
  so rather than opening a second watcher, index and MCP channel beside the first. Inside
  one process the claim is a registry (`workspace/vaults.rs`), so asking for a vault that
  is already open **focuses the window that has it**, and `:new-window` opens a second
  window on the same vault on purpose. `:vault` opens the **switcher** over the vaults the
  app remembers (`shale_core::recent` — `$XDG_STATE_HOME/shale/`, newest first, capped at
  10); switching opens the new vault in a new window and **keeps the asking window open**
  with the keyboard in it (ruled: a flow that opens a window never closes the one that
  asked). Windows on one vault share one `VaultServices` (`workspace/services.rs`): one
  index, one watcher, one backup loop, one live MCP channel and one review-queue beat per
  **vault**, not per window. Each window is one **session slot** and remembers its own
  frame on screen (`WindowGeom`), so a split window comes back split where it was. On the
  command line: `shale [vault] [--note <path>] [--graph] [--split] [--open-after <secs>]`
  — the last three are debug aids, and with no vault named Shale opens the one it opened
  last.
  **Tabs** (roadmap P3.1): the note the window shows lives in a tab, and each tab
  keeps its own scroll, folds and view. The text, the caret and the undo history
  belong to the *note* rather than the tab (roadmap P4.17): the window holds one
  buffer per note, so two tabs of one file are two views of one text, and the dirty
  dot lights on every tab showing a note that differs from its file. A new tab comes
  from `ctrl-t` / `:tabnew` (a second tab on the note in hand — the same note read
  twice), and opening a note the bar already
  holds goes to that tab instead of putting it on the bar twice — and when a *different
  pane* holds it, the tab is stolen into the pane the user is standing in, whole (its
  editor, cursor, folds and undo history travel with it). `g t`/`g T` walk
  the bar (wrapping), `:tabnext`/`:tabprev`/`:tabclose`/`:tabonly`/`:tabmove [n]`
  are the command-line doors, and the bar itself is clicked: a tab's row switches
  to it, its `×` closes it, and a dirty dot sits on the tab it belongs to. A tab is
  drawn as a rounded chip that the bar's own colour frames (top, bottom and on both
  ends), which is what makes a one-tab bar read as a tab rather than as a strip of
  chrome; the file tree's rows, the picker's panel and its rows, and the text
  field's box (along its top only, because the underline is its edge) are rounded
  from the same constant, `style.rs::CHIP_RADIUS`. The surfaces Shale paints itself
  are the rest of that look, and they are roadmap P6.9.
  A tab holds a **kind** of content, not only a note (roadmap P3.4): `TabContent` is
  `Note` or `Graph`, and the **link graph** (`space g`, `:graph`, or the palette's
  *Show the vault's link graph*) lives in a tab of its own. There is **one graph tab
  per window** — each is a simulation, and a second view of the same vault wants the
  same positions — so `:graph` again moves the frame to the tab that exists. Because
  a graph tab has no note, `Workspace::editor()` is now `Option`, and the parts of
  the window that need a note say so (`:raw` on the graph answers *no note open*,
  the bar's note-shaped segments go empty, the badge reads `graph`, and live MCP
  reports `view: "graph"` with an empty mode and a zero cursor). Opening a note from the
  graph never converts the graph tab: it goes to the tab that already holds the note,
  else the **most recently used note tab** (tracked by tab id), else a new tab.
  Closing the graph tab leaves a place to write: the tab is converted in place into
  an empty note tab under the same id. The session file keeps the graph tab's seat.
  The tab is a canvas: the counts row (notes, links, tags, missing — the ones **on
  screen**, not the ones the vault holds) over the picture the window's one force
  simulation lays out and the raw paint API draws. The pointer hovers, pans, drags a node
  (shift leaves it pinned) and clicks one to open it; the keyboard pans with the arrows,
  zooms with `+`/`-`, picks a node with `hjkl`, opens it with `enter`, and re-frames with
  `f`. `/` opens the **filter strip**: three chips (`orphans`, `missing`, `tags`) and a
  search line that narrows the picture as it is typed — a filtered node leaves the
  simulation as well as the paint, so the layout closes up around it. `escape` closes the
  strip and a second `escape` leaves the tab; both the camera and the filter come back
  with the session.
  the last tab leaves an empty tab rather than an empty window, which is what lets
  every part of the window ask for "the note" and get an answer. An exit owes every
  tab: `:wq`, a quit with autosave on, a blur and a window-manager close write them
  all, and `:q` with autosave off is refused by a dirty note in a *background* tab
  too. The session file remembers the bar, in order, with the view each tab was in.
  A tab with no file is not "nothing open" — it is a note being written, and the
  first line you type is its name. `:w` in a blank tab takes that line, cleaned by
  `shale_core::note_name`: markdown markers and the characters the filesystem
  refuses fall out, the name is capped at 60 characters, and it can never be a
  hidden file or sit above the vault. A name already taken gets a number, because
  two notes that open with the same line are the common case and the user was not
  choosing a name. `:w <name>` names it by hand instead, and a typed name may place
  the note in a folder — but a typed name that collides is refused rather than
  quietly suffixed, because a typed name is a specific request. And `:w <name>` on a
  note that **already has a file** refuses out loud: the command line will not clone
  or move a note by accident, and the bar points at `:rename`, which moves it and
  rewrites the links that point at the old name. Autosave names a blank tab by the
  same rule, silently.
  Spell and grammar checking come from a language
  server (`harper-ls --stdio` by default, named by `[spellcheck]` in `shale.toml`):
  what it finds is drawn as wavy underlines in the note and counted in the status
  bar, and vim's `K` — or resting the pointer on a marked word — opens a **popup**
  over the note with the checker's complaint and the fixes it offers (one popup at
  a time, anchored to the line it belongs to, not an OS window, and ended by
  `escape`, by a row, or by the pointer walking off either edge of it). The
  checker itself can be switched off and on without a restart (`:harper off`,
  `:harper on`). **Agent edit review** (roadmap P2.5a): an MCP profile whose
  `review = true` cannot write a note — `shale-mcp` queues the change as a pending
  file instead (see `crates/mcp`), and the window notices the queue on a one-second
  beat (the vault watcher deliberately ignores dot directories, so `.shale/` needs
  its own poll) and shows a **review strip** at the bottom of the window, above the
  status bar: one row per hunk — note, profile, line, `−N +M`, and a `stale` or
  `clash` badge — with the keys named in its header. At most **six** rows are drawn
  (`review::VISIBLE_ROWS`); a longer queue is a sliding window that the `j`/`k`
  marker walks, so the strip never eats the note. It appears only when something
  is waiting. The keys are two layers: while the strip has the keyboard (`:review`)
  bare `j`/`k` hop the marker, `y`/`x` accept and reject, `o` opens the note, `za`
  collapses a proposal (and then `y` answers all of its hunks), `escape` gives the
  keyboard back; while the note has it, only `]a`/`[a` reach the marker — which is
  why `y` and `x` never shadow yank and delete in prose. Accepting is apply-or-stale:
  the hunk goes into the **buffer** when the note is open (one undo step, cursor and
  unsaved edits intact) and onto the **disk** when it is not, and what is left of the
  proposal is written back re-anchored by the exact line shift the accepted hunk
  caused. `:q` is refused while proposals are unanswered (`:q!` leaves them queued for
  the next window); a window-manager close or a signal is never refused, and the
  files survive either way. `]a`/`[a` are owned by the vim engine rather than bound
  as a two-stroke chord, because gpui holds a chord's first key as pending input and a
  literal `[` has to stay reachable as the argument of `f`, `t` or an operator.
  Two ways the frame follows the cursor rather than the other way
  round: **focus mode** (`space d`, `:focus`) fades everything but the block the
  caret is in — a three-step ramp down to a floor, so the rest of the note goes
  quiet rather than away, with `:focus` scope `block` or `section` deciding
  how much is lit — and **typewriter scroll** (`:typewriter`) keeps the caret's
  line near the middle of the window after a jump. Both are off until asked for,
  and neither is a config key: they are state the user chose in a window, so they
  wait on the session file (roadmap P1.8). Split into `main.rs` (the
  command line and the window it opens), `acts.rs` (every action the keymap
  names — the two namespaces its `actions!` calls generate are what the keymap
  and the tests match on, so they are load-bearing, not just namespaces),
  `style.rs` (the chrome geometry shared across the window: `CHIP_RADIUS`, the one
  corner radius every chip and panel is drawn with, and the home of the radii the
  custom-painted surfaces will want — roadmap P6.9),
  `field.rs` (the one-line text field the prompt and the pickers share: the text,
  the caret, the utf-16 translation gpui's input handler speaks, and the element
  that paints it and registers the input handler), `prompt.rs`, `picker.rs` (the
  searchable list — its rows follow the pointer, and it tells the window which row
  is highlighted, which is what a preview hangs on), `ex.rs` (vim's command line:
  the word the user typed and what it means, matched exactly), `popup.rs` (the checker's panel over the note: its message, its
  rows, and the size the window uses to place it), `workspace/` (`mod.rs` the state,
  `keys.rs` the keymap,
  `tree.rs` the sidebar's keyboard state and its rows, `edits.rs` the prompt and
  the vault edits behind its answers, `open.rs` the pickers' rows and choices
  (a row is a note, a search hit, a command or a theme), `themes.rs` changing the
  palette while the window is up, including the preview the theme picker shows,
  `popups.rs` the window's one popup —
  opening, closing, and applying what the checker offered,
  `search.rs` the `/` search: the query, its matches and which one the cursor is
  on, kept here so `n`/`N` outlive the field that typed the query,
  `checker.rs` the window's half of the spellchecker (handing it the note, keeping
  it current, and turning its answers into underlines, a count and a popup's rows),
  `bar.rs` the status bar's segments (`save_indicator`, `mode_label`,
  `word_badge`) and its TTL,
  `index.rs` the vault index inside the window (the startup pass, telling the index
  what Shale's own save/create/rename/delete just did, `:wordcount`, and the daily
  backup loop),
  `exit.rs` the termination-signal exit (polling the flag the handler raised, and
  what an exit owes the disk),
  `live.rs` the window's half of the live MCP channel (publishing what is on screen
  on the frame that changed it, owning the server, and taking port and lock down on
  every graceful exit),
  `review.rs` the window's half of agent edit review (reading the queue off disk and
  badging each hunk stale or clashing — the beat that notices it is the vault's, in
  `services.rs` — and what accept/reject/collapse/open do to the buffer, the disk and
  the queue file),
  `session.rs` the session file (capture, save on the autosave beat and every
  graceful exit, restore once in `new`),
  `panes.rs` the tiling tree inside one window (roadmap P3.2: `Node` — a leaf or a
  `split{dir,frac,kids}` — its `seat`/`from_seat` conversion to the session file's shape,
  the divider drag, and `ctrl-w >`/`<` to resize the pane in hand),
  `vaults.rs` the registry that makes one vault one set of windows (which windows are on
  which vault, `:new-window`, and the claim that decides which process owns the vault's
  flock and live MCP port),
  `start.rs` the start block a blank tab paints (the vault's counts, its recent notes as
  clickable rows, the doors as key-chips) and when it steps aside,
  `tabs.rs` the tab bar and the content each tab owns (roadmap P3.1: **the editor
  belongs to the tab**, so a tab keeps its cursor, scroll, folds, view and undo
  history; the at-least-one-tab invariant; `ctrl-t`, `g t`/`g T`, `:tab*`, the tab
  bar's clicks, per-tab autosave, and what an exit owes every tab; roadmap P3.4:
  a tab holds a `TabContent` — a note or the graph — so `editor()` is optional,
  `note_editor()` is the door a note-requiring command goes through, and the
  most-recently-used note tab is where a note goes when the graph is on screen),
  `notes.rs` (opening a note into a tab and writing it back: the find-or-open rule,
  the jump record, the save, and the per-tab autosave countdown),
  `graph.rs` (the window's half of the graph: building the index and keeping it current,
  the one simulation and its beat, the filter's visibility mask and the counts that
  describe the screen rather than the vault, and the doors the graph view calls back
  through when the pointer drags a node, clicks one, or changes the filter),
  `render.rs` the frame, `testhooks.rs` the accessors only the tests call),
  `tree.rs` (turning the vault's entries
  into rows), `views.rs` (the three views, focus mode and typewriter scroll),
  `graph/` (roadmap P3.4: `mod.rs` the `GraphView` entity — a focus handle with a
  `graph` keymap context, the counts row, the camera, and the pointer's three jobs
  (hover, drag, click) and the keyboard's (zoom, pan, pick, open); `panel.rs` the filter
  strip — three chips and a search line in a `graph-filter` context of its own, so the
  graph's `hjkl`/`f`/`+`/`-` are not in the stack while a query is being typed; `frame.rs`
  the owned snapshot the window ships to the tab, with the spatial grid built over it;
  `sim.rs` the window's one force simulation and the identity-keyed slot map that carries
  a layout across an arena rebuild, slotted from the filter's mask; `render.rs` the raw
  paint pass — links, the chosen node's links, node discs and their ring, labels — the
  only place in Shale that draws with the paint API instead of laying out divs) and
  its headless tests in `tests/` (`keys.rs`, `motions.rs`,
  `blocks.rs`, `paint.rs`, `tree.rs`, `picker.rs`, `commands.rs`, `search.rs`,
  `autosave.rs`, `exit.rs`, `session.rs`, `spell.rs`, `focus.rs`, `tabs.rs` (the
  bar itself: `ctrl-t`, `g t`/`g T`, `:tab*`, a tab keeping its own cursor and undo
  history, opening an open note finding its tab, and what a quit and a blur owe a
  note that is not on screen), `graph/` (the graph tab in four files — `tab.rs`: `space
  g` opening it, one tab per window, `escape` going back to the note, the bar reporting
  no note state over it, a note opening without converting it, closing it leaving a
  place to write, the counts row, the index following the vault, and a session
  reopening the tab; `canvas.rs`: one dot per node, the layout settling and then the
  beat stopping, a prose edit that changes no links moving nothing, a new link carrying
  the old positions, and where the camera goes in and out of the session file;
  `interactions.rs`: the wheel zooming around the cursor, a background drag panning, a
  node drag pinning and letting go, a shift-drag leaving a node pinned, a click and
  `enter` opening a note, the arrows and `hjkl`, and `f` framing the graph again;
  `filter.rs`: `/` opening the strip and `escape` closing it without leaving the tab, a
  query typed as letters rather than graph commands, each chip taking its kind out of the
  discs and the counts, the search line narrowing and `ctrl-backspace` widening, and the
  filter going into and out of the session file),
  `live.rs` (the
  channel turned on: the lock it leaves, what the port answers about the note, and
  the beat that keeps it current), `review.rs` (the queue discovered at startup, the
  two layers of keys, accept into the buffer and onto the disk, the stale and clash
  badges, a hunk of two accepted one at a time, and the quit refusal), and `popup/` — `mod.rs` the fixtures,
  `keyboard.rs` the `K` and offer-list half, `pointer.rs` the resting-mouse half),
  `dim.rs` (focus mode: how far each buffer row is from the block the caret is in,
  and the colour that answers it), `editor/` (the view: `mod.rs`
  holds the state and accessors, `wrap.rs` the display model, `render.rs` builds
  the frame and the key context, `actions.rs` the key handlers, `input.rs` the
  IME/paste/click surface), `line/` (the `LineElement` that paints one display
  line in `mod.rs`, the run builder in `runs.rs`, its own tests in `tests.rs`),
  `preview.rs` (the painted form of a display line and
  the buffer <-> painted-offset map), `image.rs` (resolving an embed target to a
  vault attachment and sizing the picture), `table_view.rs` (the table grid
  geometry: column widths and cell offsets, in character cells), `theme.rs` (the
  text metrics, the monospace family choice and the `Style` -> `RunStyle`
  mapping — the colours themselves are `shale_core::theme::Palette`),
  `lsp/` (the language-server client: `mod.rs` the `Spell` entity — process,
  handshake, one open document, debounced whole-document sync, and the answers to
  the requests the *server* sends the client; `wire.rs` the JSON-RPC framing, where
  `Content-Length` counts bytes; `mapping.rs` the UTF-16-position to buffer-byte
  `mapping.rs` the UTF-16-position to buffer-byte
  translation),  `live/` (the serving end of the live MCP channel: `mod.rs` the
  loopback listener, the accept loop that blocks until woken by a connect, the token check and
  the one-request-per-connection HTTP, and `state.rs` the `Snapshot` the window
  publishes and what each endpoint answers from it) and
  `review.rs` (the strip widget itself: the queue as rows, the marker, the collapsed
  proposals, and the `review` key context — it never learns what accepting a hunk
  *does*, exactly as the popup never learns what a checker's fix is) and
  `tree.rs`.
- `crates/mcp` (`shale-mcp` binary): MCP stdio server. `main.rs` is the protocol
  loop, the dispatch (`initialize`, `ping`, `tools/list`, `tools/call`,
  `resources/list`, `resources/read`) and the scope the connection runs in
  (`--profile`, which refuses to start on a name the vault does not define),
  `vault_tools.rs` the five tools it answers for itself (list/read/write/search/
  backlinks, every path through `Vault` and then through the profile; a `write_note`
  from a profile with `review = true` is diffed against the note on disk and queued
  as a pending file rather than written, roadmap P2.5a),
  `live.rs` the four live tools that proxy a running window over loopback — offered
  only while a probe of the port in `.shale/mcp.lock` answers, and with a note name
  the profile may not read withheld —
  `pending_tools.rs` the two tools a reviewing profile is answered with
  (`pending_edits`, read-only and scoped to the calling profile's own proposals with
  each hunk marked pending or stale, and `retract_pending`, the one queue mutation an
  agent keeps for itself — accept is the user's alone), and
  `resources.rs` the three resources: `shale://status` (the pollable app-open/close
  contract), `shale://access` (this connection's own scope) and `shale://commands`
  (the generated table, when it can be found).
- `docs/`: `commands.md`, the command reference **generated** from the registry in
  `crates/app/src/command.rs` (`Command::docs()`). A test reads the file back and
  fails when it and the table disagree; `SHALE_UPDATE_DOCS=1 cargo test -p shale-app`
  rewrites it. It is a file rather than only a function because roadmap P2.3 serves
  it as an MCP resource: the standalone `shale-mcp` cannot link against the app
  binary, so the generated text is the shared artifact.
- `refs/` (**gitignored, not shipped**): local copies of the Vim help files
  (`motion`, `visual`, `change`, `insert`, `editing`, `pattern`, `repeat`,
  `quickref`, `undo`, `options`) and ~57 Obsidian help pages, fetched 2026-10-26
  so behaviour can be checked without network access. Sources and licensing in
  `refs/README.md`: the Obsidian help repo grants **no** license, so those pages
  are specification only — never copy their prose or assets into Shale.
- `tools/` (**not shipped, Python**): `theme_gen.py` generates the seven
  third-party palette modules in `crates/core/src/theme/` from upstream colour
  names, and runs the same WCAG contrast checks as the crate's readability test
  before writing anything, so a palette that would fail that test is reported
  instead of emitted — including `match_text`, the one role judged against the
  picker's two backgrounds rather than against the note's. Running it and then
  `cargo fmt --all` reproduces those files byte for byte; `git diff` on them is
  the check that tool and crate agree.

### GPUI gotchas (learned the hard way — re-read before touching the UI)

- **`overflow_scroll` clips to the scroller's own bounds, minus borders only.** Padding is
  *inside* the mask (`Style::overflow_mask` subtracts `border_widths` and nothing else), so
  anything an element paints outside its content box is only drawn if the padding that
  reserves the space is on the **scroller itself**, not on an ancestor. This cost a whole
  feature: the callout kind marks were painted 12 px left of the line's bounds, the note's
  `px_4()` lived on the workspace's note column, and the marks simply never appeared — no
  error, no test failure, just an empty gutter in a screenshot. The note's gutter is
  `style::GUTTER` applied as `editor-scroll`'s left padding for exactly this reason.
- **A mark painted in the gutter must be sized to the column, not to the row.** The clip
  crops at the column's edge in silence, and a *shaped* glyph's width follows its font
  size: `▸` at a level-one heading's 22 px shapes 13.2 px wide, past `GUTTER` minus
  `MARK_GUT`, so the fold marker was cropped on one side. Shape gutter glyphs at
  `style::GUTTER_GLYPH_SIZE` and assert the shaped range against the column in a paint
  test — a unit test cannot know a font's advance width.
- **Never use crates.io `gpui` 0.2.2.** Its Wayland backend requests a
  `wl_surface` frame callback exactly once (at first configure) and then depends
  on the compositor's callback chain; under niri that chain stalls, so the app
  keeps drawing new frames (render logs prove it) but never presents them — the
  window looks frozen at its first frame and only updates when the compositor
  forces a full redraw (resize, remap). Zed's tag `v1.25.3` has the rewritten
  frame-loop state machine in `gpui_linux` and works. `gpui_platform` /
  `gpui_linux` are **not on crates.io**, so the git pin is load-bearing.
  Debug aid: `--open-after <secs>` opens a note after the window exists, which is
  the repro for that bug.
- **Views must register their input handler during paint.** Typed printable
  characters are not keymap actions; gpui hands them to whichever handler was
  registered with `window.handle_input(&focus, ElementInputHandler::new(bounds,
entity), cx)` while painting the current frame. Forget it and every character
  is silently dropped while bound keys (enter/backspace/dd/x) keep working —
  exactly the symptom we hit. `LineElement::paint` does this once per frame
  (guarded by `MarkdownEditor::input_registered`, reset in `render`).
- **Linux keystrokes: shifted symbols arrive without shift.** gpui's
  `keystroke_from_xkb` maps a shifted symbol to the symbol itself and drops the
  shift modifier (shift is only kept for uppercase letters). So `"shift-4"`
  never matches; bind `"^"` and `"$"` literally, exactly as Zed's
  `assets/keymaps/vim.json` does. `"shift-g"` is correct for `G`. This is why
  `^`/`$` looked "not implemented" — the bindings simply never fired.
- **Counts are actions, not text input.** `1`..`9` are bound to `VimDigit1..9`
  in the `vim-normal` context and fed to the engine as `Key::Char('1'..)`; the
  engine builds the count and applies it to the next motion/operator (counts on
  both sides of an operator multiply, like vim). `0` stays the first-column
  motion and only extends a count that is already in progress. Zed does the same
  thing with a data-carrying `vim::Number(usize)` action; that derive needs
  `Deserialize` + `JsonSchema` (i.e. a `schemars` dependency), so we use ten
  unit actions instead.
- Other API notes for this version: `gpui_platform::application()` instead of
  `Application::new()`; `ShapedLine::paint` takes `TextAlign` + `align_width`;
  `Window::focus` takes `cx`; `TextRun.len` and `ShapedLine::x_for_index` are
  **utf-8 byte** offsets, while the input-handler range methods are utf-16.
- **Overlays, fonts and the two x spaces.** There is no `.absolute()/.left()/.top()`
  on `Styled` in v1.25.3 — something drawn over something else is
  `gpui::anchored().position(window_point).position_mode(AnchoredPositionMode::Window)`.
  `Styled` has `font_family`, **not** `text_font`, and a `TextRun` carries a `Font`
  but no size: the size is whatever text style the element is nested in, so a panel
  sets `font_family`/`text_size` on its root and lets its rows inherit. And a
  `HitLine`'s own x is measured **from the line's left edge** while a mouse event's
  is a **window** coordinate — the editor has margins and a table row starts further
  in again, so mixing them puts the cursor (or a hover) a few characters off.
- **A `TextRun` with `len: 0` paints in `black()`, whatever `color` says.** gpui walks its
  shaped glyphs against the decoration runs and steps over a run covering no bytes, so the
  glyphs keep the line painter's initial colour. `TextRun::default()` has `len: 0`, which is
  how the graph's node labels came out near-black on a dark canvas for weeks while looking
  exactly like an alpha bug. Always set `len` to the bytes the run covers. Thread 42.
- **One path holds at most 65535 vertices, and past that gpui draws nothing.** lyon
  tessellates into `VertexBuffers<Point, u16>`; overflow is `TooManyVertices`, `build()`
  returns `Err`, and the path is silently absent. A whole vault's links are well past it.
  Batch, and assert the batch size against the ceiling. Thread 42.
- **Every scene primitive pays a bounds-tree search for its draw order, and it is not
  linear.** `Scene::insert_primitive` → `primitive_bounds.insert(…)`; measured 2.4 µs each at
  ~4800 primitives where 1150 cost 1.6 µs each. `Window::paint_layer(bounds, …)` replaces the
  whole batch's worth of searching with one insert. Fewer primitives is not the only lever —
  batching them into one layer is the bigger one. Thread 42.
- **…but a layer is a *shared* draw order, and gpui breaks draw-order ties by primitive kind.**
  `BatchIterator` sequences the scene by `(order, kind)`, and `PrimitiveKind` runs Shadow,
  Quad, Path, Underline, Sprites, Surface — so inside one layer **every quad is drawn before
  every path**, whatever order they were painted in. Wrapping a whole view in a single
  `paint_layer` reorders it by type: that is how the graph's links (paths) came to be drawn on
  top of its nodes (quads), covering them. Use one layer **per phase**, in the order you want
  them stacked — each layer overlaps the last, so `BoundsTree::insert` hands them increasing
  orders. Pinned by `layers_are_painted_in_the_order_they_were_opened`. Thread 42.
- **`Path::push_triangle` is gpui's front door for hand-built geometry, and it does not
  inline across the crate boundary.** It is what `PathBuilder::build_path` loops over, so
  calling it is the correct way to build a path by hand — and on 18k links it costs 30% more
  than writing the six `PathVertex`s into `path.vertices` (a public field) and growing
  `path.bounds` yourself, because gpui's own calls inline and yours do not. Measured on the 5k
  vault at whole-vault zoom: 2.49 ms of links through `push_triangle`, 1.85 ms writing the
  vertices. Both produce the same path; `a_hand_built_link_is_the_path_gpui_would_stroke`
  compares vertices, bounds and normals against gpui's own stroked path, so the shortcut is
  only allowed to be exactly that. Thread 43.
- **A path's vertices are copied three times per frame no matter what produced them.**
  `Window::paint_path` scales the path for the device factor and `Scene::insert_primitive`
  clones it into the scene's array, and the caller had to own it to get it there. A
  `PathVertex` is 32 bytes, so a 1000-link batch is 192 KB and a whole vault is ~11 MB of
  copying a frame. That is the floor under the graph's paint cost, and it is why a paint
  cache buys 15% at whole-vault zoom and 30% closer in, rather than the 70% the tessellation
  alone would suggest. Thread 43.

### Testing

- `crates/core`: pure-Rust unit tests (vault, markdown, search, buffer, vim).
- `crates/app`: headless UI tests via gpui's `test-support` feature
  (`#[gpui::test]` + `VisualTestContext::simulate_keystrokes/simulate_input`),
  which is how input-path regressions get caught without a live window.
- Manual Wayland checks: `grim` for full-screen, `niri msg action
screenshot-window --id <id> --write-to-disk true` for a single window, and
`niri msg --json windows` to find the window id.
- Graph fixtures: `python3 tools/graph_vaults.py` writes six deterministic
  vaults under `examples/graph/`, never committed, in two shapes. `100`/`1k`/`5k`
  are the stress shape — `MOC` hubs, star/bridge/leaf link budgets, one
  component, one tag on 468 notes — good for frame cost and filters. The
  `organic-*` set at 100, 1k and 5k is the realistic shape: topic folders of 2–9
  notes (174 at 1k, 839 at 5k), bridges carried by about one note in ten,
  cluster-local tags with a spread cap, a journal chain, and 374 orphans, so
  natural clustering has something to find (`organic-5k`: 378 components, widest
  node 75, vs one component and a node of 468 in `5k`). Each `organic`
  fixture carries a `.fixture.json` ground-truth group map. Counts, the checks
  every fixture embeds (self-links, colliding stems, links inside code, edges
  written both ways), and `--stats` are in `examples/graph/README.md` and
  `graph-view-plan.md` §Fixtures.
- **Paint and frame benchmarks live in the test binary and are `#[ignore]`d**
  (`tests/graph/paint_bench.rs`). Run them from the **release** test binary: a debug build
  measures 5–10× the work and its fixed costs (lyon, font shaping) do not scale the same
  way, so a debug number points at the wrong things. Two traps in writing one: a
  `div().size_full()` at the root of a gpui test window resolves to **height 0** (definite
  width, automatic height) and `canvas` has no intrinsic height either, so a bench canvas
  culls everything and reports fixed overhead as if it were the workload — size the div from
  `window.viewport_size()` and put `.size_full()` on the canvas element; and **a bench that
  does not mirror the production path measures its own difference**, which is how this one
  came to blame a 1.4 ms cost on the link scan when it was the bench re-running `Camera::fit`
  over every node each frame. Thread 42.
- **A row of that sweep is not comparable with another row of it.** The same code measured in
  two rows of one sweep has come out 20% apart on this machine (load average 10, 16 cores),
  which is more than most of the differences the table looks like it is reporting — one run
  had the cached link row *slower* than the uncached one and the cached whole-frame row
  faster, which is not a possible pair. What can be trusted is
  `graph_paint_cache_pays_for_itself`: one window, one picture, the variants alternating
  round by round so the machine's own drift lands on every side of the comparison, fastest of
  `ROUNDS` rounds kept. Any A/B claim about the paint path goes in that test, not in a
  difference between sweep rows. Thread 43.
- Run the test binaries under `ulimit -v` when working on anything that scans
  text (a scanner bug can allocate until the OOM killer takes the editor down —
  see the table postmortem).
  Current peak RSS of the test binaries (2026-11-03, app 388 / core 441 with 10
  ignored / mcp 35 tests — core's `db::` tests cost it nothing worth mentioning: 12.5
  MB to 16 MB, and the app's 79 MB to 96 MB is the eight `tests::index` windows that
  each open a real DB plus one headless window per test, which is nowhere near the
  200 MB line worth investigating):
  core 18.4 MB, app 95.0 MB,
  mcp 5.7 MB. The
  app binary's *address space* (not RSS) is far larger because of gpui/wgpu
  reservations, and it now needs **4 GB or more** — a 1 GB cap makes it die in an
  80-byte allocation. Build with `cargo test --workspace --no-run`, then run each
  `target/debug/deps/<name>-<hash>` binary under `sh -c 'ulimit -v N; /usr/bin/
  time -v ./binary'`; never wrap `cargo test` itself, and re-derive the hashes
  after a rebuild.
- **The live channel is off in the shared test config, and that is load-bearing.**
  Every `Workspace::new` with `[mcp] live` on spawns an accept-loop thread and binds
  a loopback port; across ~300 headless tests that is ~300 thread stacks of *virtual*
  address space, which is what made the 4 GB guard fail at 74 MB RSS. It also wrote
  `.shale/mcp.lock` into every test vault, which is what made a test that counts what
  a command created find one file too many. `tests::mod`'s `workspace()` turns it off
  beside `spellcheck` and `index` for exactly that reason, and `tests/live.rs` turns
  it back on. A test that turns it on must not leave it running.
- **The queue beat is on in every test vault, on purpose.** Unlike the live channel it
  starts no thread of its own beyond gpui's task, binds nothing, writes nothing, and
  `pending::list` on a vault with no queue is one failed `read_dir` — it does not
  create `.shale/pending-edits/`. So a test that counts files in the vault is safe, and
  the review tests can drive the queue by writing files the way `shale-mcp` does and
  calling `scan_pending` directly rather than waiting on simulated time. Where a test
  wants the *beat* rather than a direct scan, `Clock::pause` past `PENDING_POLL` does
  pump it: gpui's test executor makes a timer ready, and `run_until_parked` runs what
  that woke.
- **Two test windows made with `open_window` are two sets of vault services, not one.**
  `Workspace::new` builds its own `VaultServices`; only the registry shares one between
  the windows of a vault (`vaults::open_vault_window`, then `open_extra_window`). A test
  that wants to prove something is per-vault — one queue beat, one walk, one live port —
  must open its second window through the registry, or it passes while proving nothing:
  `one_queue_reaches_every_window_on_the_vault` was that test until it was rewritten, and
  the mutation that should have failed it (fan out to one window only) went green.
- **A two-stroke keymap chord swallows its first key.** gpui holds the first keystroke
  of a multi-stroke binding as pending input and never delivers it as text, so binding
  `"[ a"` in `vim-normal` broke `f[` — the literal `[` no longer reached the editor's
  input handler. The rule this taught: any key the vim engine may need as a *literal*
  (the argument of `f`, `t`, `r` or an operator) must be bound as its own action and
  have its chord owned by the engine, the way `space`, `z`, `s` and `r` already were.
  `]a`/`[a` are `VimCloseBracket`/`VimOpenBracket` plus `Pending`-style state in the
  engine (`after_bracket`), and `core/src/vim/tests/chords.rs` keeps the literal case
  tested.
- **Two agents, one `target/` — resolved 2026-10-31.** The graph track
  (`crates/core/src/graph/**`, `pub mod graph;`, the `petgraph` lines in the two
  Cargo.tomls, and `PROGRESS.md`) was the other agent's work and has landed; the
  split no longer applies, and `crates/core` is shared again. The lesson stays in
  the next bullet.
  - **Prefer polling the real build to making a copy.** A scratch copy is a hazard,
    not a shortcut: cargo's artifact name for a workspace member does not include
    its path, so building the copy with `CARGO_TARGET_DIR` pointed at the project's
    `target/` writes artifacts under *the same filenames* — and afterwards `cargo`
    calls the real crate `Fresh` (touching its sources does not help) and runs the
    scratch binary. Found the hard way: 180 tests "passed" from a binary whose
    `shale-core` had no `graph/` in it. If a copy is used anyway, give it its own
    target dir, then `cargo clean -p shale-core -p shale-app` in the project and
    rebuild before trusting anything. The standing instruction is to wait for the
    real build to go green.
- The headless harness (`tests/mod.rs::workspace`) turns `[spellcheck]` **off**.
  It would otherwise start a real `harper-ls` per window: several hundred
  megabytes of other people's dictionaries across the suite, and a gpui test
  scheduler that drops a still-pending local task from another thread and
  panics. `tests/spell.rs` covers the window's side with a command that cannot
  start, and `lsp/`'s own tests cover the protocol without a server.
- The same harness turns `[index]` **off**: a DB file and a writer thread per window
  is not what a keymap or a paint test is about. `tests::index` opens one on purpose
  with `indexed_vault`, which writes the notes *before* the window exists so the
  startup reconciliation has them to find rather than racing with them, and waits for
  that pass (it reads the vault on a background thread).

### Open threads (write findings here as they come up)

- **Live preview stage 2a — the markers are hidden.**
  `shale_core::mdlayout` answers the two questions the paint needs:
  `hidden_ranges` (which bytes of a row to leave unpainted) and `visible_pieces`
  `visible_pieces` (which remain). `is_marker` hides a heading's `#` (and the space after it, so a
  heading is not indented), a blockquote's `>` (but *not* its space, which is what
  leaves the quote visibly indented), every `Style::Punctuation` — emphasis
  delimiters, a code span's backticks, a link's brackets, an escaped marker's
  backslash — plus `LinkUrl` and the new `LinkTarget`, the `target|` of an aliased
  wiki-link, and a thematic break's dashes (which the line element replaces with a
  rule across its width). Deliberately kept: list bullets and numbers, task
  checkboxes, `#tags` and the ``` fence lines (the only sign of where a block
  starts).
  `mdstyle` had to change to make that expressible: the backticks of a code span
  and the brackets of a wiki-link are now `Punctuation` spans *outside* the
  content, and `[[target|alias]]` reports the alias as the link. So the note reads
  `Welcome` rather than `[[Welcome]]`, and `an aliased link` rather than
  `[[alias|an aliased link]]`.
  **The rule:** a row is active — its markers stay visible — when the cursor is in
  it or the selection touches it; every other row is painted as its reader sees it.
  That is Obsidian's behaviour and it is what keeps the syntax editable. Hiding is
  only a paint decision: the buffer, the undo history and the file keep every
  byte, and `live_preview_hides_markers_off_the_cursor_row` asserts both halves.
  **Two coordinate spaces.** A painted line is no longer one contiguous buffer
  range, so `preview::PieceMap` (`buffer start, buffer end, painted index`) is the
  only way between them. `LineLayout::build` makes the painted string from a
  display line's pieces; `rebase_spans`/`rebase_links` clip the scanner's spans
  onto it (a span across a hidden marker becomes two, in order, so the scanner's
  "later span wins" rule still holds); and every `HitSegment` carries a map, which
  is what keeps `x_for_offset`/`offset_for_x` — clicks, IME placement, the cursor
  and selection quads — exact. A hidden marker's offset resolves to the character
  after it, so clicking where the `**` used to be lands on the word
  (`a_click_lands_on_visible_text`).
  **Wrap model:** `display_lines` wraps the *visible* text and maps each
  `Boundary.ix` back through `offset_for_visible_index`, so a break can never fall
  inside a hidden range; a break exactly at a piece seam belongs to the piece that
  follows, which leaves the hidden gap on the line above. The wrap cache is now
  per row and keyed on whether that row's markers were hidden, so moving the
  cursor re-wraps only the two rows whose state changed rather than the note.
  **Tables:** the grid paint still receives the raw row (it decides what of it to
  draw) but builds each cell from the row's hidden ranges, so a cell shows
  `Welcome`, not `[[Welcome]]` (`a_table_cell_hides_its_markers`). Consequence to
  revisit: `table_view::column_widths` still measures the *raw* content, so a cell
  containing markers gets a slightly wide column; measuring the painted text is part
  of the wide-glyph/display-column rework.
  **Done since (see the stage 2b bullet below): callouts, the fence lines of a
  code block, and inline images.**

- **Live preview stage 2b — callouts, collapsed rows, inline images — done.**
  - **Callouts** (`> [!warning] Watch out`). `mdstyle` gained `CalloutKind`
    (Obsidian's types plus its aliases: `caution`→Warning, `faq`→Question, …,
    and `Other` for anything it does not know) and two styles:
    `Style::Callout { kind }`, one span per line of the box, and
    `Style::CalloutTitle { kind }` for the header. A callout is a blockquote
    whose first line opens with `[!name]` (an optional `-`/`+` fold marker) and
    it runs until the first line that is not part of a quote. `[!` and `]` are
    emitted as `Punctuation`, so live preview hides them like any other syntax,
    but **the type name is kept and painted as the title** — Obsidian capitalises
    it ("Note"), we show the buffer's own bytes, which is what keeps the painted
    text mappable to buffer offsets. Painting: `RowStyle.callout` carries the
    kind, `theme::callout_accent(kind)` picks the colour, and `LineElement` draws
    a full-width `CALLOUT_BG` quad plus a 2 px accent bar on the line's left edge
    (`a_callout_is_painted_as_a_box` checks the box follows the block and that the
    header's brackets come back on the cursor's row).
  - **Collapsed rows.** `Buffer::set_display_segments` now distinguishes a row
    with **no entry** (one unwrapped line) from a row with an **empty vec**, which
    means the UI does not draw it at all: it contributes no display line, so
    `display_line_count`, `display_range`, `display_index_for` and the vertical
    motions step over it, and an offset inside it resolves to the line after
    (`buffer::tests::a_collapsed_row_takes_no_display_line`).
    `MarkdownEditor::collapsed_rows` marks two kinds: the ``` lines of a fenced
    block the cursor is not inside, and a table's `---` delimiter row. Both come
    back the moment the cursor is on them (for a fence, anywhere in its block;
    for the delimiter row, also when the cursor is on the header above it — see
    the delimiter-row note below), which is what lets the user still type a new
    table's delimiter row or edit a fence. Consequence for tables: with the
    delimiter row gone, the rule under the header is painted along the header
    row's bottom edge (`TablePaint::rule_below`), so a table no longer shows an
    empty band under its header. The wrap cache gained `collapsed` and `no_wrap`
    flags so a cached measurement is never reused for a row whose state changed.
  - **Inline images.** `markdown::line_image_embed` recognises a row that is
    *nothing but* an embed — `![[att.png]]`, `![[att.png|300]]`,
    `![[att.png|300x200]]`, `![alt](path =300x200 "title")` — and returns the
    target plus any size suffix. `Vault::list_attachments` (everything that is
    not a `.md`) and `Vault::resolve_attachment` (exact path → case-insensitive
    path → file name or stem, shortest path winning) do the Obsidian-style name
    lookup. `crates/app/src/image.rs` turns those into a per-row `ImagePlan`, and
    `fit_size` sizes the picture: the note's size suffix or the file's own size,
    scaled down to the editor's width and `MAX_HEIGHT` (600 px), never enlarged.
    The editor is given the vault and its attachments with
    `MarkdownEditor::set_vault`; each frame it asks gpui with
    `window.use_asset::<ImgResourceLoader>(Resource::Path(..))` (which decodes in
    the background and redraws when the file arrives) and `LineElement` paints it
    with `window::paint_image`. An image row never soft-wraps, its display line
    is as tall as the picture, and its painted text is empty with an identity
    `PieceMap`, so clicking the picture puts the cursor on the row and the source
    comes back. Verified live: `![[demo.png|300]]` in the demo vault draws the
    320×180 png 300 px wide.
    Still open: an embed inside a paragraph (only whole-row embeds are drawn as
    images), and a `|alias` suffix on an embed is read as "no size".

- **Tables — done: model, editing, and the grid widget.**
  `shale_core::table` holds the model (`table/mod.rs`: parsing, cell lookup,
  offset-to-cell resolution) and the edits (`table/edit.rs`: add, drop and move
  rows and columns, and where the cursor lands afterwards);
  `mdstyle::table_row_flags` and
  `mdstyle::is_table_delimiter_row` are public so the styler and the editor ask
  the same question and can never disagree about which lines are a table. A
  `Table` is `rows` + `columns` + the index of the delimiter row. Each `Cell`
  carries three ranges: the **content** (`start..end`, padding and pipes out),
  the **region** between the pipes (`span_start..span_end`, padding in) and the
  **pipes** (`open_pipe` / `close_pipe`). Navigation uses the pipes: the pipe
  that *closes* a cell belongs to that cell, the pipe that *opens* it belongs to
  the cell on its left, so every offset in a row resolves to exactly one column
  (`every_offset_in_a_table_row_resolves_to_a_cell`). That total ownership is
  what prevents the "weird skipping around" the user has seen in other apps.
  Ragged rows get synthetic empty cells (`Cell::is_synthetic`) so the column
  count never varies between rows. Edits **splice** rather than rewrite: dropping
  a column removes exactly that cell's region plus its closing pipe, inserting
  one adds `  |` (or ` --- |` on the delimiter row, which keeps the row a valid
  delimiter), so a hand-aligned table stays aligned where the user left it.
  Every edit re-positions the cursor through `landing()`, which re-identifies the
  table by the buffer row it starts on and clamps the requested `(row, column)`:
  deleting the last row or column selects the cell that took its place, and if
  the table itself is gone (its delimiter row was deleted) the cursor is left
  where the edit put it rather than jumping to some other table.
  **Postmortem — this cost the user an OOM kill.** The first cell scanner pushed
  a boundary for every `|` but never advanced past it, so *any* line containing a
  pipe looped forever allocating until the kernel killed the editor at 20 GB. The
  fix is one `i += 1`; `table::tests::a_row_of_only_pipes_terminates` is the
  regression test. Run these binaries under `ulimit -v` when touching this area —
  peak RSS afterwards: core 4 MB, app 19 MB, mcp 3 MB. Note that the **app** test
  binary needs more than 600 MB of *address space* (gpui/wgpu reservations, not
  touched pages), so cap it at 1 GB or more; the core binary runs fine at 500 MB.
  **Bindings (implemented in the vim engine + keymap):** `Shift+H`/`Shift+L`
  column left/right, `Shift+J`/`Shift+K` row down/up, `dd` delete row, `DD`
  (`shift-d`) delete column, `Shift+I` empty the cell and insert, `o`/`O` insert
  an empty row below/above, `|` insert a column after, `\` insert a column
  before, and **`alt+h`/`alt+j`/`alt+k`/`alt+l` move a whole row or column**
  (`table::move_row`/`move_column`: the columns or rows between the cursor and
  its destination rotate by one, the delimiter row never moves, and the cursor
  follows what moved). `J`/`K` inside a table step **cell to cell** in the same
  column, which is what the user asked for after other apps skipped around
  (plain `j`/`k` went back to being ordinary line motions later — see the
  delimiter-row note below);
  `A` appends at the cell's end rather than the row's. A find that would land
  outside the cell counts as "not found" (so `f|` works — the closing pipe
  belongs to the cell — and `d3x`-style sweeps stop at the content edge, as do
  `dw`/`d$`). `H/J/K/L` are bound in the visual context too, where they extend
  the selection; `D`, `|`, `\` and `alt+hjkl` are normal-mode only, since `D` in
  visual is the selection operator. **Caveat:** `D` is not `d$` yet (it was
  unbound before), so if we want vim's `D` it needs a different key or a
  table/non-table split. As with every new bound key, the half-typed-command
  path was checked: `f|`, `f\`, `fH` arrive through the pending-find arm, which
  runs before the table match. `alt+hjkl` arrives as the plain letter with the
  alt modifier (xkb leaves a letter's keysym alone under alt, unlike shift),
  mapped to `Key::AltChar(c)`; `keymap_matches_the_linux_keystroke_shape` pins
  that shape. If the user's compositor uses Alt as its modifier key these bindings
  will never reach the app — rebind rather than debug.
  **Painting.** A table row is *not* painted as markdown: `table_view::plans_by_row`
  turns each table into a grid in **character cells** (the widest content per
  column plus a one-cell gutter on each side), and `LineElement` paints each
  cell's content at its column offset with vertical rules on every boundary and a
  shaded header row; the delimiter row is collapsed out of the display model and
  the rule under the header is painted in its place. Consequences worth
  remembering:
  - A table row **never soft-wraps** (`display_lines` gives it one segment), so
    the buffer's display model and the paint stay in step;
    `a_table_is_painted_cell_by_cell` asserts one display line per row and one
    painted piece per cell.
  - Because the painted text is no longer one string, a painted line is recorded
    as `HitSegment`s (one per cell, or one for an ordinary row) and every x <->
    offset question goes through `HitLine::x_for_offset` / `offset_for_x`. The
    cursor and selection quads are computed per cell.
  - Geometry is in character cells, so it is exact for the monospace family the
    editor resolves but not for wide glyphs (CJK/emoji) — the same limitation as
    the tab/display-column work above.
  - A table wider than the window overflows: there is no horizontal scroll yet
    (`HitLine::width` is kept for exactly that).
  - Verified live (screenshot of `examples/demo-vault/Markdown Tour.md`): aligned
    columns, grid rules, shaded header, no visible pipes or dashes, and the
    wiki-link and tag styling still applied inside cells. The cursor landing in a
    cell still needs a check by the user (no key-injection tool is installed).

  `column_widths` counts characters, not display cells, so CJK/emoji columns
  will not line up until the tab/width rework noted above.

- **Table polish round (the user's feedback) — done.**
  - **Character motions step cell to cell.** `h`/`l`/`w`/`b`/`e` inside a cell
    are no longer "undone at the boundary": at a cell's edge they step into the
    neighbouring cell, and they never come to rest on a cell's padding or on a
    pipe (`vim::snap_cell_motion`). Which end of the neighbour they land on
    follows the motion: `l`, `w` and `b` arrive at its first content character,
    `h` and the inclusive `e` at its last; at the edge of the row the cursor
    stays on its own cell's content instead of escaping into the gutter. `0` now
    lands on the cell's first content character like `^` (it used to land on the
    padding), and `$` on its last.
  - **`J`/`K` can leave the table.** They used to be captured as cell-to-cell
    motion and clamped, so the cursor was trapped. `step_cell_rows` walks the
    table's *navigable* rows and, when the count runs past the top or bottom,
    comes to rest on the edge row and hands the leftover steps to the ordinary
    line motion, so the cursor walks out (`j_and_k_walk_out_of_the_table`).
  - **The delimiter row is not a cell.** `Table::cell_at` refuses every offset on
    it, `cell_clamped` snaps a request for it to the nearest row with cells (the
    one below, else the one above), and `navigable_rows` is what the shifted
    vertical motions walk, so `J`/`K` never land on the rule. (Both of those
    changed afterwards: plain `j`/`k` are ordinary line motions again and *can*
    stop on the row once live preview draws it, and `table::clickable_offset`,
    which snapped a click on the painted rule into the cell below it, was removed
    — see the delimiter-row note below.) Consequence: `dd` can never target the
    rule, and if a cursor does end up there the engine treats that line as
    ordinary text.
  - **One table edit = one undo step.** `delete_column`, `insert_column`,
    `move_row` and `move_column` splice every row, so they open a buffer undo
    group; `Buffer::delete_range`/`insert_at` now use `snapshot_for_edit`, which
    joins an open group instead of closing it (`a_table_edit_is_one_undo_step`
    checks undo *and* redo). `dd` and `shift-i` were already single edits.
  - **`---` is painted as a rule.** `mdlayout::is_marker` hides `Style::Rule`, so
    a thematic break's dashes are hidden on any row the cursor is not on, and
    `LineElement` draws a `TABLE_LINE` quad across the full width of the line in
    their place (like the fenced-block background). `RowStyle.rule` carries the
    flag from the spans; the dashes come back on the cursor's own row so they
    stay editable (`a_thematic_break_is_painted_as_a_rule`, and verified live:
    the rule spans the editor's width at the row's vertical centre).
  - **Wiki-links do not span lines** — in Shale and in Obsidian. The scanner is
    line-based (`markdown::tests::multiline_link_ignored` pins it), so a link
    broken across two source lines is plain text. `examples/demo-vault/Markdown
    Tour.md` had exactly that and now keeps each link on one line; if a note ever
    looks like its links stopped resolving, check for a line break inside `[[…]]`
    before debugging the parser.
  - Still to check in a live window (no key-injection tool is installed, so this
    needs the user): cell-to-cell `l`/`h`, `H`/`L` landing on content, `j`/`k`
    escaping the table, the rule line being skipped, single-step undo for `DD`
    and `alt+hjkl`, and whether the user's compositor swallows `alt+letter`.

- **Font family: `font("monospace")` does not work on Linux.** gpui's Linux text
  system (`gpui_wgpu::CosmicTextSystem`) matches a family name *literally*
  against the installed font families, and no family is named `monospace`, so
  `load_family` finds nothing, `TextSystem::resolve_font` falls through to its
  built-in `fallback_font_stack`, and the user's system answered **Adwaita Sans**
  — a proportional UI font. Worse, that fallback path resolves the *fallback*
  font, so the requested `weight` and `style` are dropped: `font(...).bold()` and
  `.italic()` returned the same `FontId` as regular text, which is why bold and
  italic looked identical. Fix: `theme::pick_mono_family` matches the config's
  `appearance.font_family` (empty = auto) against
  `window.text_system().all_font_names()` and falls back to a preference list of
  real monospace families, ordered so families with genuine bold **and** italic
  faces come first (JetBrains Mono, DejaVu Sans Mono, Adwaita Mono, …) — gpui
  never synthesizes a missing face, and Noto Sans Mono (the usual fontconfig
  `monospace`) has **no italic**, so italic emphasis would still be invisible if
  it were picked first. The resolved family is used for the text style *and* the
  line wrappers, and is logged once at debug (`editor font family family=…`);
  if nothing matches, a warning says text will use gpui's fallback. Verified
  live: JetBrains Mono, and bold/italic are now clearly drawn. Note that for a
  monospace family the bold and regular advances are identical (8.4px at 14pt),
  so a width comparison cannot detect bold — check pixels, not metrics.
- **Live preview, stage 1 (syntax styling) — done.** `shale_core::mdstyle::
  style_spans(text)` returns `StyleSpan { start, end, style }` over the whole
  buffer: absolute byte offsets on character boundaries, sorted by `(start,
  end)`, with block spans (heading, quote, fenced code) emitted *before* the
  inline spans inside them so a consumer that applies them in order ends up with
  the inline style winning. It is line-based and deliberately pragmatic (the
  subset Obsidian renders, not full CommonMark); fences and inline code spans
  suppress inline markers; a GFM table is only recognised when a delimiter row
  containing a pipe is present. The scanner knows nothing about painting —
  `theme::RunStyle::for_style` is the only place a `Style` becomes colours and
  fonts, which is also where a TOML theme will hook in.
  Painting (`line.rs::build_runs`): each display line gets a **per-byte**
  `Vec<RunStyle>` (default plain, spans applied in order, then the resolved /
  unresolved wiki-link colour over the top), and adjacent equal styles are
  coalesced into `gpui::TextRun`s. `TextRun.len` is a utf-8 byte count, so a
  multi-byte character just contributes several bytes and needs no special
  handling. **The run lengths must tile the line exactly** — gpui matches runs
  against glyphs by byte count — which `line::tests::runs_tile_the_line`
  asserts. Run *backgrounds* (inline code, `==highlight==`, fenced blocks) need
  a separate `ShapedLine::paint_background` pass before `paint`; `paint` alone
  only draws glyphs, underline and strikethrough.
  **Wrap-model agreement (re-check this before changing anything):** bold and
  italic runs measure wider than the regular face the wrapper uses, so
  `display_lines` picks the wrapper **per row** — a row containing a heading /
  strong / quote span is wrapped with `font("monospace").bold()` (`wide_rows()`
  computes the flags in one forward walk, since spans and rows are both in
  offset order). Over-measuring is safe (the row just breaks earlier);
  under-measuring makes a painted segment overflow the wrap width and puts j/k
  out of step. `tests::styled_markdown_keeps_the_wrap_accurate` holds that
  invariant, and `tests::editing_a_styled_note` covers the style cache (keyed on
  `Buffer::change_id`, like the wrap cache) after edits.
  **Sizes and blocks (added on top of stage 1):** heading rows are painted
  larger (`theme::font_size(level)`, and `line_height(size)` keeps the body
  line's leading ratio, so a display line's height follows its size). Because
  wrapping must agree with the paint, `row_styles()` computes one `RowStyle`
  per buffer row — `wide` (a face wider than regular), `heading` (the largest
  level on the row) and `block` (inside a fenced block) — and the frame builds
  one `LineWrapper` per (level, wide) pair, indexed by `wrapper_index`. A fenced
  block's background is a full-width quad painted by the line element rather
  than a run background, so it reads as a block; `mdstyle` therefore distinguishes
  `Style::CodeBlock` (fenced content) from `Style::Code` (inline spans).
  `tests::headings_are_painted_larger` checks a heading row is both wider and
  taller than a body row.
  Deliberately *not* done yet (stage 2): hiding markers, inline images, callouts,
  and any per-run font size (`shape_line` takes one size per line, which is why
  sizes are per display line, not per run).
- **Soft wrap — done.** `Buffer` holds a _display model_: the UI calls
  `Buffer::set_display_segments(rows_of_absolute_byte_starts)` each frame, and
  every vertical motion (`j`/`k`, `desired_col`) works on flat display-line
  indices, so wrapped rows step like neovim and the core stays unit-testable
  without any UI. The app gets break points from
  `window.text_system().line_wrapper(font, size).wrap_line(&[LineFragment::text(
row)], width, IndentAdjustment::NoIndent)`, whose `Boundary.ix` is a **byte
  offset into the row** (add `line_start(row)` for absolute). Boundaries are
  cached per `(buffer change_id, width)`; `Buffer::change_id()` bumps on every
  mutation (including edits inside an undo group — forgetting that produced
  slices containing `\n` and a `shape_line` debug_assert panic).
  Wrap width comes from `scroll_handle.bounds().size.width`, i.e. the **previous
  frame's** layout: the first frame has 0 width (no wrap) and a resize takes one
  frame to catch up. The scroll container's width is definite (viewport minus
  sidebar), so there is no content-driven feedback loop — verified live: 940px
  transient then a stable 1781.6px in a 2042px viewport.
  **Measurement is exact, verified by test** (`wrap_model_versus_shaped_widths`,
  `wrap_stays_accurate_for_tabs_and_unicode`): `fc-match monospace` is Noto Sans
  Mono (8.4px/char at 14px), `LineWrapper`'s per-character sum equals
  `shape_line().width()` to the last digit, and every painted segment fits the
  wrap width (widest 1915.2px of 1920px) even with tabs, accents, CJK and emoji.
  gpui gives one cell per character, so a **character** column is the column the
  user sees. `display_lines()` now hands the buffer _exactly_ the segments it
  paints (previously the buffer got raw cached segments and the paint re-validated
  them — two index spaces that could desync the cursor's row); the tests assert
  the model's ranges equal the painted ranges.
  Screen vs logical motions (vim's own split): `0`, `^`, `$` (and `d$`, `c$`)
  are **display-line** motions; `A` and `I` stay **row**-wise
  (`Buffer::row_first_non_blank` / `row_last_char_motion`). `A` steps off the
  row's last character with `move_right_stay_on_line`, never `move_right`: an
  empty row has no last character to step off, and a step that may cross the
  newline begins the append on the row below (the same trap in the visual-mode
  `A`; both tested). `desired_col` is a
  character column within the display line, and the ruler reports character
  columns.
  Still open in this area:
  - **j/k is still slightly off in a live window** (user-confirmed after the
    character-column fix). The headless invariants all pass, so the suspect is
    the _width_ the break points are computed from rather than the character
    math: `LineWrapper` sums per-character advances while painting uses shaped
    lines, and the width itself is the previous frame's container bounds. Rework
    later: drive the display model from shaped geometry (an x-offset based
    desired column resolved with `closest_index_for_x`, Zed-style) instead of
    character counts, and take the wrap width from the current frame's layout.
    **Big suspect found since:** the editor was not being drawn in a monospace
    font at all (see the font bullet below), so character columns were not
    visual columns. Re-test j/k now that the family resolves to a real mono font
    before doing the shaped-geometry rework.
  - The buffer row is no longer visible anywhere (the ruler shows the display
    row, as vim does).
  - Tabs render as one cell in gpui, so a tab-indented note looks different from
    vim/neovim; if we want real tab stops the wrap and the column math both need
    to expand them.
- **ctrl+letter keys: the keymap used `+` instead of `-`.** Fixed. gpui's
  keystroke syntax separates modifiers with `-` (`ctrl-z`); `Keystroke::parse(
"ctrl+z")` does _not_ error, it returns one literal key named `"ctrl+z"` that
  can never match what the platform delivers. That silently killed **every**
  ctrl binding: undo/redo, `ctrl-s` save and `ctrl-q` quit. The headless test
  passed for ages because `simulate_keystrokes("ctrl+z")` parses with the same
  parser as the binding, so the typo matched itself. `tests::
keymap_matches_the_linux_keystroke_shape` now dispatches the platform's real
  keystroke shape (`key: "z"`, `control: true`, `key_char: None`) straight
  through `Keymap::bindings_for_input`, which is how a keymap mistake gets
  caught without a live window.
  Platform facts worth keeping: `keystroke_from_xkb` maps ctrl+letter to the
  letter (`key_utf32 <= 0x1f` → `+0x40`, lowercased) and sets **no** `key_char`
  for control characters; `prefer_character_input` is always `false` in
  `gpui_linux`, so `Window::input_preference()` is always `KeyBindings` and can
  never be the reason a binding is skipped. A keystroke observer logs
  `action = None` both when no binding matched _and_ when a binding matched but
  no `on_action` listener consumed it — so "no action" does not by itself mean
  "no binding". That observer now logs at **trace** (it fires for every
  keystroke and flooded the console at debug): use `RUST_LOG=shale=trace` when a
  keybinding needs diagnosing, and keep it off for normal runs.
- **Undo granularity** is now: one insert session = one step, `cw`/`o` + typing =
  one step, each normal-mode operator = one step. Vim coalesces slightly
  differently; revisit if it feels wrong in practice.
- **j/k across wraps**: the reported "sometimes wildly off" could not be
  reproduced — the wrap model is provably identical to what is painted (see the
  soft-wrap bullet), and gpui's `scroll_to_item` only scrolls the minimum to keep
  the line visible. The two real defects found on the way were the byte-column
  `desired_col` and the model/paint index spaces, both fixed; the logical `$`/`0`
  (which jumped to the end of the _row_, several rows down) is the most likely
  thing the report was describing. Needs a re-test in a live window.
- **Text objects — done** (`iw`/`aw`, `ip`/`ap`, with `d`/`c`/`y` and counts).
  `Buffer::word_object` / `paragraph_object` return the range; the engine holds a
  half-typed `Pending::TextObject { op, count, around }` so the operator resumes
  when the scope key arrives. `i`/`a` are already bound (`VimI`/`VimA`), so no new
  keymap entries were needed. A count before the scope (`d2aw`) extends the range
  over the following objects. `aw` follows vim's whitespace rule exactly: trailing
  run if there is one, otherwise the leading run (so `daw` on the last word of a
  line eats the space _before_ it), and on whitespace it takes that run plus the
  word after.
- **Visual mode — done** (`v` charwise, `V` linewise). Motions extend the
  selection, operators act on it and drop back to normal, `o` swaps the ends,
  `i`/`a` extend it with a text object, `I`/`A` insert at the near/far line,
  `d`/`x`/`c`/`s`/`y`/`p` all work, escape and `v`/`V` exit or switch form.
  **Selection model**: the buffer keeps `(anchor, head)` where `head` _is_ the
  cursor, and a charwise visual selection is **inclusive** of the character under
  the cursor (vim's model). `Vim::selection_range(&buffer)` (public) turns that
  into the exclusive byte range used by operators, painting and `ctrl-shift-c`;
  the editor paints from it rather than from `buffer.selection()`, which would
  paint one character short. Motions run with the selection **cleared** (they
  measure from the cursor, and `move_left`/`move_right` would otherwise jump to
  the anchor) and are then re-anchored; a text object sets its own selection and
  must not be re-anchored.
  The `vim-visual` **key context needs the motion bindings**: `keybindings()` now
  binds the shared list for `["vim-normal", "vim-visual"]` and keeps `u` (undo) and
  `enter` normal-only, since vim uses `u` in visual for lowercasing. The keymap
  regression test checks the visual context too; the platform's shape for `V` is
  `key: "v"` with `shift: true` (not `key: "V"`).
- **Motion inclusivity follows vim's docs** (vimhelp.org `motion.txt`, worth
  re-reading before "fixing" anything here): `w`/`b`/`0`/`^`/`f`/`t` are
  **exclusive**, `$` and `e` are **inclusive**. So `w` lands on the _start of the
  next word_ — not on the gap between words — which is why `dw` deletes the word
  plus its trailing space and why `vw` reaches one character into the next word.
  (An attempt to make `w` stop on the gap was tried and reverted: it breaks `d2w`
  and contradicts the docs.) `de` was off by one character and is now inclusive.
- **`.` repeat — done.** The engine records the command being typed
  (`Vim::command: Vec<Cmd>` where `Cmd` is `Key(Key)` or `Text(String)`); when a
  command finishes and changed the buffer it becomes `last_command`, and `.`
  replays it through `handle_motion_key` (`Vim::repeat_last`). An insert session
  is part of the recording: the editor calls `Vim::note_inserted` from
  `insert_edit`, so `cw`+typed text and `o`+typed text replay as one change and
  `.` never leaves the engine in insert mode (the replay ignores `EnterInsert`
  and inserts the recorded text itself). Counts are recorded with the command;
  commands that change nothing are not recorded, so `.` after a plain motion is
  `Unhandled`.
  **Binding caveat (this bit us):** a key that is bound in the keymap can also be
  the _argument_ of a half-typed command — `fv` must find a literal `v`, `f.` a
  literal period. Unbound characters arrive through `replace_text_in_range`, but
  bound ones arrive as actions, so the engine has to route them: the Find and
  TextObject arms run before the motion match, the digit branch is skipped while
  `waiting_for_literal()`, `.` repeat is guarded by it, and `handle_visual_key`
  forwards straight to `visual_motion` when an argument is pending. Any new bound
  key needs that path checked.
- **One-keystroke edits — done** (`r`, `~`, `s`, `S`, `C`, `D`, `X`, `Y`), each
  verified against real vim (`vim -es file -c 'normal! …' -c 'w! out.txt'`, which is
  the form that keeps `:normal`'s insert text; the `-S script` form mangles it, and Ex
  mode starts on the *last* line, which reads as a phantom off-by-N if you forget).
  `r` is its own pending state (`Pending::Replace`), not an operator: it takes a
  literal character, writes it `count` times, leaves the cursor on the last character
  written (vim), and never touches the register. `~` switches the case of `count`
  characters and moves the cursor one past them, staying put at end of line. `s`/`S`/
  `C`/`D`/`X`/`Y` are recorded as their operator-plus-motion equivalents (`cl`, `cc`,
  `c$`, `d$`, `dh`, `yy`) so `.` repeat and the linewise flag come for free.
  Two rules came out of it:
  - **An operator that sweeps nothing registers nothing.** `X` at column 0 and `D` at
    end of line are no-ops in vim; they were clobbering the register here, and `c0`
    opened insert mode over text it had not removed. `apply_operator` now returns
    `Stay` when `lo == hi`.
  - **A linewise change keeps its line.** `dd` takes the line break with the line;
    `cc`/`S` must not, or the change lands on the line below. `Buffer::change_lines`
    is the sibling of `delete_line` for exactly this, and it puts the cursor on the
    emptied line whichever end of the range the surviving break sits at.
  `r` also had to join the literal-argument path: `rx` types a literal `x`, so the
  Replace arm runs before the motion match and a digit after `r` is the character, not
  a count (`r5` writes `5`).
- **WORD motions — done** (`W`, `B`, `E`), and they are the motion that fits
  Markdown: a WORD is delimited only by blanks, so `**bold**`, `[[a link]]` and
  `code.rs` move in one step. `big_word_back` is a separate walk in `buffer/words.rs`
  rather than a flag on `word_back`: the two rules disagree about almost every
  character in a note, and a shared function with a boolean would have been a way to
  stop thinking about that. Two things came with them:
  - **A forward word motion at the end of the buffer stops at the line.** vim's
    cursor cannot sit past the last character, so `d4w` on a note's last line empties
    the line instead of taking the line break and joining the line below. `apply_operator`
    clamps the sweep; `word_end`/`big_word_end` stay put rather than stepping onto the
    buffer's closing break. This also fixes the same overshoot in `w`/`e`.
  - **`ciW` is not `dW`.** `cW` sweeps the WORD *and* the gap after it; `ciW` is the
    inner-WORD text object and leaves the gap. vim makes the same distinction; it is
    worth remembering when an operator looks one character wrong.
  `iW`/`aW` as text objects came with the objects below.
- **Text objects — done**: the bracket pairs (`i(`/`a(` and its `)`/`b` spellings,
  `[`/`]`, `{`/`}`/`B`, `<`/`>`), the quote objects, `iW`/`aW`, and counts on the
  word, WORD and paragraph objects. Either character of a pair names it, and the
  object answers from the bracket itself as well as from anything between the two.
  Three things the probes settled:
  - **A count counts units, not objects.** vim reads the text as alternating
    object/gap units starting from the cursor's object, and ends the sweep at the end
    of the Nth unit for `i` and the 2Nth for `a`. Hence `d2iw` takes the word *and*
    its space but not the next word, while `d2aw` takes both words and the gap. The
    loop in `vim/motions.rs` keeps the object an even unit reached in `open` so the
    odd unit can finish taking it; without that the search finds the same object
    twice and the count stops at one.
  - **A word object at a line end ends the sequence.** There `aw` reaches *back* to
    the word's leading space instead of forward, and that is vim's signal that the
    units stop: `d2aw` on `hello world\nsecond` stops before the line break. The
    engine sees it in the object's own range (`object.0 < scan`) rather than guessing.
  - **Backslashes are not escapes in pair matching.** vim's `di(` on `(a\)b)` closes
    on the backslashed paren; matching vim meant *removing* an escape rule that
    looked obviously right.
  Brackets inside a code span or a fenced block stay text, which is the difference
  Shale already makes for quotes and for the same reason — `di(` in prose should not
  see what a code block happens to hold.
- **The vim cross-check harness.** `crates/core/src/vim/tests/vimtable.rs` is the
  case table; run with `--ignored` and it prints the engine's answers, and
  `scripts/vimcrosscheck.py` feeds the same cases to `vim -es` and diffs the two
  (53/55 agree). The two that differ are pre-existing object semantics, not new
  ones: `da"` leaves the space after the closing quote (Shale's quote object is the
  pair and nothing else), and `dip` stops before the paragraph's last line break
  where vim takes it. New vim work should add its cases to that table before a
  behaviour claim goes in the docs.
- **`J` — done**: joins the line below, in normal mode and in visual (the lines the
  selection touches). The whitespace rules are not the obvious ones and all of them
  came from probing vim: the break becomes a space and the next line's leading
  whitespace goes with it; a next line that is blank once stripped contributes no
  space at all; a line that already ends in whitespace is not given a second
  separator; and after `.`, `?` or `!` vim's default `joinspaces` inserts *two*
  spaces, which Shale keeps (mid-line, the second space costs Markdown nothing).
  Two things worth remembering:
  - **The count spans lines, and the cursor stays on the first join.** `3J` removes
    two breaks but parks the cursor where the first join happened, which is what
    makes `JJ` walk and `3J` not.
  - **A note ending in a line break has no empty line below it.** `Buffer` counts
    that break as a final empty row, so `J` on the last real line would otherwise
    eat the file's closing newline; `join_lines` skips the phantom row.
- **`;` and `,` — done**: repeat the last `f`/`t`/`F`/`T`, forwards and backwards,
  as a motion and as an operator motion (`d;`). What is repeated is the *command*,
  inclusivity included, which produces vim's odd-looking case and it is kept rather
  than smoothed over: after `tw` the cursor sits one character before the one it is
  looking for, so `;` re-runs an exclusive find that cannot move. A count that cannot
  be satisfied moves nothing at all (`fw3;` on three `w`s leaves the cursor on the
  first), and an operator whose repeat finds nothing is cancelled rather than
  deleting an empty range.
- **`gv` — done**: puts the last visual selection back, in the mode it was in and
  with the cursor on the end it was on. The memory is of the last *area*, kept even
  when an operator consumed it, so `viwd` then `gvd` deletes the same text twice, as
  in vim. No new bindings: `g` and `v` already reach the engine.
- **Registers — done**: `"` before an operator or a paste picks the register. `a`-`z`,
  `0`, `1`-`9`, `"-`, `"_`. No new bindings: `"` was already bound so the quote text
  object could reach the engine, and the engine now reads a bare `"` as the register
  prefix. Three rules were read out of vim's own `:reg` dump rather than assumed, and
  two are not what you would guess: a `"`-named register **also** fills the unnamed
  one (the prefix picks an *extra* register, it does not hide the operation), and a
  delete reaches the numbered list only when it took a whole line or crossed one — a
  small charwise delete goes to `"-` and leaves the numbers alone.
- **A yank does not move the cursor** (fixed alongside): `0ywp` pastes where the yank
  started, not where its motion ended.
- **The cross-check harness was lying by omission** until 2026-11-05: `vim -es` runs
  in *compatible* mode and loads the user's vimrc and viminfo, which is a different
  vim from the one anyone types in — compatible mode does not fill numbered registers
  at all. Both `scripts/vimcrosscheck.py` and the scratch probe now run
  `vim -es -N -u NONE -i NONE`. The count went 53/55 → 62/64 with the nine register
  cases added; the two holdouts are still the `"` quote object and the paragraph
  object.
- **`gd` follows a heading anchor (roadmap P4.6a) — done 2026-11-06**: `[[note#The Fall]]`
  opens the note *and* puts the caret on that heading; `[[#The Fall]]` searches the note
  already on screen. A missing heading opens the note at the top and says
  `no heading “The Fall” in morgoth` rather than refusing — the note is almost certainly the
  right destination. `gD` drops the anchor: a heading never becomes part of a file name.
  The lookup is `transclude::heading_row`, shared with embeds, so a jump and an embed
  cannot mean different headings from the same written anchor.
- **Read-only transclusion (roadmap P4.0a) — landed 2026-11-06**: a line that is
  nothing but `![[note]]` or `![[note#Heading]]` paints the other note's lines under
  itself, in the note's own font and the source's own markdown, with a rule in the
  gutter and a step right per nesting level. The host's buffer is untouched and its
  display model is unchanged — the body is a view, invisible to `j`/`k`, search, folds
  and the ruler, which is the same promise P2.5b's phantom rows made. The resolver lives
  in `crates/core/src/transclude.rs` (pure, 14 tests); the bodies are cached per editor
  and dropped when the vault *or the host note* changes — the host is an input to every
  answer, which a test caught the hard way. The depth cap (3 levels) and the chain (a
  note already on the path never expands again) make an embed loop impossible rather
  than merely expensive; over-cap and cyclic embeds show a name badge. The bodies are
  dressed exactly like the note's own rows — markers hidden through the same
  `PieceMap` path, spans re-based onto the painted text, curly quotes, and heading text
  sized by level — because an embedded heading at body size reads as wrong even once its
  `#` is gone. `gd` into an embed and click-to-open are still open.
- **Editable transclusion (roadmap P4.0b) — design pass done 2026-11-06, nothing built;
  `transclusion-plan.md` is canonical.** The binding rule that gates the build: **a note is
  open once per window, whether it got there by tab or by embed.** An editable embed is the
  first second holder that invariant would forbid, so the registry (roadmap **P4.17**:
  per-window `path → Entity<Buffer>`, borrowed by tabs and embeds alike) is P4.0b's *first*
  commit, not a later cleanup — building the visible feature first ships the tab-plus-embed
  collision as a bug. That requires splitting what `shale_core::Buffer` conflates: model
  (`text`/`undo`/`redo`) to the registry, per-view state (`display_segments`, `folds`,
  `read_only`) out to the view, and `dirty` — which sits per-view in the editor today — onto
  the entry. The caret deliberately stays in the buffer: **one caret per note per window**,
  the same invariant the tab bar already enforces. Interaction rulings: enter by click or
  `ctrl-]` (vim's tag jump), exit by `ctrl-o` (the jump chain, not a new stack), one level of
  editing, one scroll axis (the host's), and **the seam is a buffer boundary — everything
  buffer-scoped stops there**, stated as *the view scrolls freely, the caret never crosses on
  its own* so `ctrl-d`/`ctrl-f` fall out correctly.  All eight edge-case questions were ruled the same day
  (§7 of the plan); the sharpest is that **one note may appear several times in one host,
  showing different sections at once**, with the caret's block editable, the others views that
  badge when their section stops resolving, and the body cache keyed on `Buffer::change_id`
  rather than any polling.
- **Inline review overlay (roadmap P2.5b) — done: a queued proposal is now painted in
  the note it belongs to, not only in the strip. The ruled shape that made this cheap:
  a **removal is not phantom** — the line is already in the buffer, so the note's own row
  is struck through in `diff_delete` with the hunk's bar down its left edge. Only
  **additions** are phantom rows, and they hang off the display line they belong beside
  rather than joining the scroller's children, which keeps the display-line index space
  exactly the buffer's: `j`/`k` step past them, search cannot match them, folds and the
  ruler never see them, and the caret cannot be on one. A hunk that no longer fits has no
  placement (`diff::place` returns `None`), so it is not painted at all — an overlay
  offering a change the accept would refuse is worse than no overlay, and the strip still
  lists it badged stale. `za` over a line under review folds that hunk's additions to a
  `−N +M` count; the strip's `za` collapses the *list* row, and the two collapse states
  are deliberately separate widgets.
- **Two-layer keys** (the part of P2.5b that lives in the vim engine): over a line a
  proposal speaks for, bare `y` / `x` / `za` belong to the proposal; everywhere else they
  are vim's. The guard is `no pending operator && no count && on_review_line` — a count
  or an operator means the user is spelling a vim command, so `2y` and `dy` stay vim's
  even over a struck line, and visual mode always stays vim's. The editor hands the
  engine its review rows **one keystroke before the keystroke**, not when the queue
  changed, so a hunk stops being under review the instant it stops fitting. The note's
  `y` names the hunk under its own cursor and moves the strip's marker there; the strip's
  `y` names the marked one.
- **Not implemented yet in vim mode** (re-checked 2026-11-05 against the engine: no
  case operators, no blockwise visual): `C`/`S` in visual, repeating a text
  object in visual to extend it, `i[`/`a[` in visual mode (the `[`/`]` bindings live
  in normal mode only, because the review chords `]a`/`[a` are there and `a` means
  something else in visual), blockwise `ctrl-v`, the case/replace operators
  (`g~`, `gu`, `gU`) in visual, insert-mode
  deletions/arrows inside a `.` replay.
- **Cursor model nits**: `Buffer` cursors may sit at `text.len()` (between
  characters) while vim's normal-mode cursor always sits *on* a character, so
  `w` at the end of a buffer can leave the cursor one position past the last
  character; normal mode should clamp. Related: `dd` on the last line leaves the
  cursor on the empty row the trailing newline leaves behind, where vim steps up
  to the previous line.

- **The table's delimiter row comes back next to the cursor.** The `---` row is
  still collapsed out of the display model (it takes no vertical space at all)
  *unless* the cursor or the selection touches it or the header row above it,
  which is where a cursor in the table usually is. When it is drawn it is painted
  as its own grid row, cells and all, so `:---`, `---:` and `:---:` are visible
  and editable (dim, from `Style::TableRule`), and the rule under the header is
  painted exactly once: along the delimiter row's **top edge** when that row is
  drawn, along the header's **bottom edge** (`TablePaint::rule_below`) when it is
  not. `table_view::plans_by_row` takes the frame's `collapsed` flags to decide
  which, so `render.rs` now computes `collapsed_rows` before the plans.
  - **`j`/`k` versus `J`/`K` inside a table** (the user's choice): the shifted
    forms are the cell-to-cell motions and skip the delimiter row
    (`step_cell_rows` walking `Table::navigable_rows`); plain `j`/`k` are *not*
    table commands at all and fall through to the ordinary line motions, which
    follow the display model — so they step onto the rule row exactly when live
    preview is drawing it, which is how the cursor reaches it to fix alignment.
    `Table::clickable_offset` (which snapped a click on the rule into a
    neighbouring cell) is gone: a collapsed row has no display line to click, and
    a drawn one is real text.
  - **The delimiter row is the floor of a column's width**: `column_widths` no
    longer skips it, so a column can never be narrower than its `:---:` and the
    drawn row cannot overflow into its neighbour.

- **Theming — done (first pass).** Colours are data, not paint sites.
  `shale_core::theme::Palette` is one struct of 0xRRGGBB *roles* (`bg`, `fg`,
  `dim`, `link`, `table_line`, `callout_warning`, `ui_status_bg`, …) with twenty
  built-in values — `Palette::DARK`, `Palette::LIGHT` and the family palettes in
  `theme/{catppuccin,tokyo_night,gruvbox,nord,dracula,solarized,one,rose_pine}.rs`
  — and `Palette::DEFAULT` (Mocha)
  is what a vault that names no theme gets; `callout_accent(kind)`
  reads its colours off the palette, so a theme can retune one callout type
  without touching the rest. `appearance.theme` in `shale.toml` names a built-in
  or a `<vault>/.shale/themes/<name>.toml` file, which sets `base` and overrides
  only the roles it cares about (`bg = "#282828"`); unknown keys and malformed
  colours are errors, and a theme that cannot be found or parsed is logged and
  falls back to `Palette::DEFAULT` rather than stopping the editor.
  `theme::palette_for` does the resolution, `Workspace::new` calls it once and
  shares the `Rc<Palette>` with the editor, which hands it to every
  `LineElement`.
  - **The app's `theme.rs` no longer holds colours.** It owns the parts that
    need gpui: `RunStyle::for_style(style, &palette)` / `RunStyle::plain(&palette)`
    (the single place a markdown `Style` becomes a painted run) and the text
    metrics. `DEFAULT_FONT_SIZE` is the fallback; `font_size(level, base)` scales
    every heading from the base, and `line_height(size)` keeps one ratio
    (`LINE_RATIO`) at every size.
  - **`appearance.font_size` is wired up.** The editor holds `font_size`, uses it
    for the wrappers, the char-cell width, the heading sizes and the scroll
    container's `text_size`, so a bigger base means bigger headings *and*
    correctly measured wrapping. `set_font_size` no-ops when the size is
    unchanged, which keeps the wrap cache valid.
  - **The window chrome is themed too**: the sidebar, its border, the hovered and
    active tree row and the status bar are `ui_*` palette roles, so a light theme
    is light end to end.
  - **Verified live** (screenshots): `theme = "light"` end to end, and a
    `gruvbox.toml` (`base = "dark"` plus `bg`/`fg`/`link`/`ui_bg`/`table_line`/
    `callout_warning`) at `font_size = 18` — the note, sidebar, table grid and
    callout bar all followed, and the headings scaled with the base size.
  - **Catppuccin added (2026-10-27).** The four flavours are built in, their
    hexes verbatim from `palette.json` v1.8.0 of `catppuccin/palette` (**MIT**,
    hence copyable into this crate under either of its licenses), and every role is
    filled from
    Catppuccin's own style guide (`docs/style-guide.md` in `catppuccin/catppuccin`):
    Base/Mantle/Crust for the panes, Text for body and headings, Rosewater for the
    cursor, Blue for links and tags, Overlay 1 for the dim markers, Subtext 0 for
    quotes, the Surfaces for code/table/hover backgrounds, Yellow/Peach/Red for the
    warning/failure/danger callouts. `selection` and `highlight_bg` are the guide's
    accent-over-Base opacities composited to a flat colour, because a `Palette` has
    no alpha. Flavours resolve by name and with a `catppuccin-` prefix, and are
    legal `base` values in a theme file. **The default theme is now `mocha`**
    (`Palette::DEFAULT` / `Palette::DEFAULT_NAME`, used by the config default,
    `palette_for`, the editor's initial palette and the load-failure fallback).
    - The built-in contrast test now walks `Palette::BUILT_INS` instead of the two
      originals, and its `luminance` helper is real WCAG relative luminance (the
      sRGB channels linearized before weighting). The old shortcut weighted the raw
      0-1 channels and under-reported mid-tones so badly that Catppuccin Frappé's
      text scored 3.4:1 where it is really 8.1:1; the floors are unchanged.
  - **Seven more families added (2026-10-27).** Fourteen more built-in palettes,
    so twenty in all: `tokyo-night` / `-storm` / `-light`, `gruvbox-dark` /
    `-light`, `nord`, `dracula`, `solarized-dark` / `-light`, `one-dark` /
    `-light`, and `rose-pine` / `-moon` / `-dawn`. Each is its upstream's own
    values, not a port's: Tokyo Night from `lua/tokyonight/colors/` in
    tokyonight.nvim plus the workbench shades of the official VS Code themes
    (the origin repo moved from `enkia/` to `tokyo-night/`), Gruvbox from
    `colors/gruvbox.vim` — including the way it re-binds its own `bg0..bg4` /
    `fg0..fg4` names in light mode and its `Visual`/`LineNr`/`Comment` highlights,
    Nord from `src/nord.scss` and the use its four groups document for
    themselves, Dracula from its published eleven-colour table, Solarized from
    its tone ladder, Rosé Pine from `palette.json` (whose README also gives the
    `rose-pine-moon` / `rose-pine-dawn` spelling), and One by *evaluating* Atom's
    HSL definitions and the LESS shades it derives (`@syntax-gutter`, the
    `lighten(@syntax-bg, 10%)` selection, `@level-3-color`), which is how it lands
    on the expected `#282c34` / `#abb2bf` / `#3e4451` / `#21252b` without anyone
    copying a hex.
    - They are written by `tools/theme_gen.py`, which maps upstream colour
      **names** onto Shale's roles and refuses to emit a role that fails the
      crate's readability floors — all 14 pass, each ratio printed. Where a
      palette genuinely has no colour for a role the tool composites one and says
      so in the generated comment: Nord's quiet text roles (nord3 on nord0 is
      1.7:1), Dracula's chrome (its palette has no third surface), Solarized's
      code span and table header, and `selection`/`highlight_bg` throughout, since
      a `Palette` has no alpha. Atom's LESS `lighten()` cannot lighten a 98%
      background, so One Light's surfaces darken.
    - Names are lowercase ASCII file stems (so `frappe`, not `frappé`,
      and `rose-pine`, not `rosé`); every built-in is a legal `base` in a vault
      theme file, and the two spellings people actually type resolve:
      `catppuccin-` prefix as before, plus `-dark` on a family whose dark variant
      carries the bare name (`tokyo-night-dark`, `rose-pine-dark`). A bare
      `gruvbox` or `one` stays unresolved rather than guessing a mode.
    - Tests: the readability test now walks 20 palettes, and
      `the_other_families_are_built_ins` plus `the_built_in_list_is_a_set` cover
      the names, the aliases, `base`, uniqueness, and that every name is a plain
      file stem.
    - **A picker row's matched characters are a colour, not a box
      (2026-10-27).** Quick-open, the command palette and vault search used to
      wrap every matched character in its own `div` with `highlight_bg` behind
      it. That was ugly twice over: the row is a flex container with `gap_2`, so
      each single-letter box sat eight pixels from the next, and the box was the
      colour `==highlight==` uses in the note. A row is now **one
      `gpui::StyledText`** whose runs come from `picker::runs`: matched stretches
      in `Palette::match_text`, everything else in the chrome's `ui_fg`, no
      background.
      The matcher's adjacent single-character ranges are coalesced first, so a
      matched word is one run and keeps its kerning.
    - **`match_text` is a new `Palette` role** — 29 roles at the time, 53 now
      (see the theme-roles thread below) — filled by
      `theme_gen.py`'s tables for the seven families and by hand for the
      Catppuccin flavours and `dark`/`light` — and a theme file can set it
      (`match_text = "#fab387"`). It is judged against the two surfaces a picker
      draws on rather than against the note: 3.0:1 on `ui_bg` (an ordinary row)
      and 2.5:1 on `ui_active_bg` (the highlighted row, where the rest of the row
      is still body text at full contrast). Both floors are in the crate's
      readability test and in the generator. Each family takes its warm accent —
      Tokyo Night's orange, Gruvbox yellow in dark and orange in light, Nord's
      nord8, Dracula's orange, Solarized's yellow and orange, One's `modified`
      and `orange`, Rosé Pine's gold — except where that colour cannot clear the
      floors: Latte falls back to its Mauve (its Peach is 1.6:1 on a highlighted
      row) and Rosé Pine Dawn to its pine (its gold is 1.5:1 on its own base).
    - **A theme picker: done** (2026-10-28, and it closed this item's "restart to
      change the theme" premise). `:theme [name]` and the palette's *Change the theme*
      both switch the palette while the window is up, the picker previews the palette
      its highlighted row names, `escape` puts the old one back, and a chosen theme is
      written back to `appearance.theme`.
  - **Still not done here**: no per-role preview UI (a theme file is edited as text),
    and no theme that follows the desktop. Fenced code now has `code_text` painted and
    the `code_*` token roles filled but unused, waiting for tree-sitter.

- **Folding (heading sections) — done (2026-10-27).** `shale_core::fold` answers
  the two questions the view needs: `fold_regions(text)` (a heading owns every row
  below it until the next heading of its own level or a shallower one, so regions
  nest; a `#` inside a fenced block is not a heading because the region scan goes
  through `mdstyle`'s spans) and `fold_view(regions, state, line_count)`, which
  turns the closed regions into per-row `collapsed` flags plus a `marker` count on
  the row that opens each fold.
  - **Folds live on the `Buffer`, next to `display_segments`, because both are
    view state.** The vim engine runs the commands (`za` toggle, `zc` close, `zo`
    open, `zd` remove, `zM` close all, `zR`/`zE` open all — `Pending::Fold` in the
    engine, and the command letter arrives through the action that key is already
    bound to, so only `shift-r`/`shift-m`/`shift-e` needed new bindings) and the
    display model reads the result. `Buffer::fold_view` is ORed into the rows live
    preview already hides, so a folded row takes no display line and `j`/`k`, the
    ruler, `ensure_cursor_visible` and the wrap cache all follow for free. That is
    the whole integration, and the buffer's text never changes.
  - **A fold is keyed on its heading's text, not its row or offset** (`FoldKey
    { text, ordinal }`, the ordinal telling repeated headings apart). Rows and
    offsets both move when the user types; the heading's text does not, so a fold
    survives edits anywhere else in the note and disappears if the heading itself
    is renamed or deleted. `set_text` (opening another note) clears them.
  - **A closed fold never hides the cursor.** `Buffer::clamp_cursor_out_of_folds`
    walks the cursor up to the heading that opens the innermost fold covering it,
    then repeats outward, so `zM` from the middle of a note lands on the outermost
    heading. Without that, `display_index_for(cursor)` would point at a row that
    has no display line at all.
  - **The marker is painted, not spliced into the text.** `LineElement { fold:
    Some(n) }` shapes `⋯ n more lines` as its own `ShapedLine` in prepaint and
    paints it after the row's text in `palette.dim`, because the marker has no byte
    in the buffer and must not enter the `PieceMap` that maps clicks and the IME
    back to offsets. It goes on the row's *last* display line, so a wrapped heading
    gets one marker. `HitLine::fold_marker` records where it was drawn and a click
    inside it toggles the fold (`input::on_click` checks it before the text
    hit-test) — the only pointer affordance, since there is no fold gutter.
  - **`zd` and `zE` coincide with `zo` and `zR`** here: a fold is a closed region
    derived from the headings, not a stored definition, so opening it *is* removing
    it. Remember that if fold state is ever saved and restored per note.
  - Verified live: `# Welcome` in the demo vault folded to
    `Welcome ⋯ 9 more lines` with the rest of the note gone. `za`/`j`/`k`/`zM`/
    `zR` and the marker click are covered headlessly (`tests/keys.rs`,
    `tests/paint.rs::a_folded_heading_is_marked_and_clickable`, which clicks
    through `simulate_click`).
  - **Not done here**: folding fenced blocks, callouts and tables (the region model
    is not heading-specific — `level` is the only field that knows about headings —
    so those are additive), fold state per note on disk, `zz`/`zt`/`zb` scroll
    commands, and `zn`/`zi` (enable/disable folding).

- **List, task and quote continuation on Enter — done (2026-10-27).**
  `shale_core::continuation` answers one question about a byte offset:
  `enter_action(text, offset, in_code)` returns `Continue { text }` (a newline
  plus the marker the new row should open with), `Clear { start, end }` (the row
  holds *nothing but* its marker, so delete it and leave the row blank — this is
  how a list ends without typing a second empty item) or `Newline`.
  - **The marker shapes are the scanner's.** `mdstyle::block::list_marker_end`
    and `task_checkbox` became `pub(crate)` and are re-exported from `mdstyle`,
    so live preview hides exactly the markers this continues and the two can
    never disagree about what a marker is. `row_marker` reads the row's indent,
    then any number of `>` markers (each with its optional single space), then a
    bullet / number and an optional task checkbox.
  - **Rules:** the indent is preserved, so a nested item continues at the same
    depth; a task always continues as `- [ ] ` whatever the row being continued
    held; a numbered item counts up and keeps its zero padding (`08.` → `09. `,
    `3)` → `4) `); a quote keeps its `>` markers, and a list inside a quote keeps
    both. `in_code` — the UI says the row is inside a fenced block — suppresses
    all of it, so a `-` in code stays a `-`.
  - **The app applies it in insert mode** (`editor/actions.rs::on_newline`): the
    marker text goes in through `buffer.insert` + `insert_edit`, so it joins the
    insert session's undo group and `.` replays it as ordinary typed text.
    `Clear` uses `buffer.delete_range` + `insert_edit("")`. `row_is_code` asks
    the style scanner for the row's spans instead of tracking fences a second
    way.
  - **Known limits.** A marker *removal* cannot be replayed by `.`
    (`note_inserted("")` records nothing), so `.` after a list-ending Enter
    repeats nothing; a nested item keeps the source row's indent rather than
    deepening; a callout's body continues as a plain `> ` and does not keep the
    callout header (Obsidian behaves the same way).
  - Tests: ten in `continuation.rs`, plus
    `enter_continues_list_task_and_quote_markers` and
    `enter_on_a_marker_only_row_ends_the_list` in `tests/keys.rs`. Undo finding
    from writing them: an insert session really is one group, so
    `i - one <enter> two <esc> u` empties the buffer rather than leaving `- one`;
    the test that checks the marker is not its own step uses `A <enter> <esc> u`.
    Needs a live check by the user (no key-injection tool is installed).

- **File tree: create, rename, delete — done (2026-10-27).**
  `shale_core::Vault` gained the checked edits: `create_note` (adds `.md`, never
  overwrites), `create_dir`, `rename`, `delete` and `delete_dir`. Every name goes
  through `checked_rel` (rejects `..`, absolute paths and `FORBIDDEN_NAME_CHARS`)
  and `guard_unprotected`, which refuses anything under a dot directory so
  `.shale` and `.git` stay untouched. `delete_dir` refuses a non-empty folder,
  and `list_dirs` exists so an empty folder still gets a row.
  **The prompt is a sibling of the tree, not a child.** gpui enables a binding
  when its context appears *anywhere* in the focused element's stack
  (`Keymap::binding_enabled`), so rendering the prompt inside `tree-scroll` would
  let the tree's `j`/`k` swallow the letters being typed. `prompt.rs` is a
  `Prompt` entity (`EntityInputHandler` + `Render` + `Focusable`) whose field is
  a custom `PromptField` element that registers an `ElementInputHandler` during
  `paint` — that is how typed characters arrive without any key binding. (An
  `Element` impl also needs `impl IntoElement` or `.child()` will not take it.)
  **Bindings.** Global `ctrl-n` new note, `ctrl-shift-n` new folder,
  `ctrl-shift-r` rename, `ctrl-shift-d` delete, `ctrl-b` focus the tree. In the
  tree context: `j/k/up/down`, `h/l/left/right`, `enter`/`space` open, `escape`
  to the editor, `n`, `shift-n`, `r`, `shift-d`. In the prompt context only
  `enter`/`escape`/`backspace`/`ctrl-backspace`/`delete`/`left`/`right`, because
  printables come from the input handler and binding them would open a second path
  to the same text.
  **Decisions worth remembering.** A delete happens only when the answer is
  exactly `yes` (case-insensitive); anything else closes the prompt with "delete
  cancelled". An *invalid* name leaves the prompt open with the text in it so it
  can be fixed: `apply_prompt` returns `Result<()>` and `answer_prompt` handles
  the declined delete, because `?` only works in a `Result`-returning fn.
  Closing a prompt returns focus to whatever held it (`prompt_return_focus`), so
  a rename started in the tree keeps you in the tree. Rename prefills the file's
  *stem* and `sibling_path` puts the `.md` back. New notes and folders land in
  `target_dir()` — the selected folder, else the folder of the selected note,
  else the folder of the open note, else the vault root. Every folder starts
  expanded.
  **Not done here.** Renaming or deleting does **not** rewrite the wiki-links
  that point at the note (Obsidian does rewrite them); that needs a decision
  about aliases and embeds first. File watching is still missing, so an edit
  made outside Shale is invisible until restart.
  **Test findings.** `WindowHandle::update` plus `window.dispatch_keystroke` in
  the same closure panics ("already being updated"), so a live keystroke sequence
  cannot be driven that way. And because focus returns to the editor when a
  prompt closes, a tree-context key typed afterwards lands in vim instead — that
  is what broke one of these tests. New tests: six in `vault.rs`, ten in
  `tests/tree.rs`, which exercise the whole path (`ctrl-n`, type the name through
  the input handler, Enter, then read what reached the disk). Live check: the
  prompt renders and the user's own keystrokes landed in the field.
- **File watching — done (2026-10-27).** `Vault::signature` walks the vault once
  and stamps every path it finds: `Stamp::File { len, mtime }` for a file,
  `Stamp::Dir` for a folder. `watch::VaultChanges::between` compares two
  signatures into `added` / `removed` / `modified` (in path order, because a
  signature is a `BTreeMap`). A folder's stamp is its *existence*, never its
  mtime: adding a child rewrites the folder's mtime, and the child is in the
  signature anyway, so stamping the folder too would report every edit twice.
  **Polling, not inotify.** `workspace::start_watcher` re-walks the vault every
  750 ms on a background thread (`background_executor().spawn`, so the walk never
  touches a keystroke) and hands the new signature to
  `Workspace::apply_disk_changes`. `shale-core` stays dependency-free, and the
  same pass is what the planned vault database will use to decide which notes to
  re-index. The watcher holds only a `WeakEntity`, so closing the window ends the
  loop. `Rc<Vault>` cannot cross a thread, so the watcher carries a `Vault` copy.
  **What a change does.** The tree always follows the disk (`refresh_entries`).
  The open note is re-read only when the buffer is clean; with unsaved edits the
  buffer wins and the status bar says `changed on disk; ctrl-s will overwrite it`
  (or `deleted from disk; your edits are still here`, so `ctrl-s` can write the
  note back). A clean note deleted elsewhere is cleared, like our own delete.
  **Shale re-stamps after its own edits** (`resign`, called from `save` and from
  `apply_prompt`), or every save would come back as somebody else's edit and
  reload the note out from under the cursor.
  **Tests.** Six in `watch.rs` (add / edit / delete / rename / folder-mtime-ignored
  / no-change), five in `tests/tree.rs` through `check_vault_now`, which is what
  the timer calls. Live check: a note created in a terminal appeared in the tree
  and vanished again when it was removed, without restarting.
  **Follow-ups:** the watcher re-walks the whole vault each tick, which is fine
  for a few thousand notes and worth replacing with a real watcher (or the
  database's incremental pass) for a big one; an external edit to a *dirty* note
  is reported but never merged; and a rename elsewhere looks like delete + add,
  so an open note that was renamed out is not followed to its new path.
- **Fuzzy matching and quick-open — done (2026-10-27).** `shale_core::fuzzy`
  matches a query as a case-insensitive subsequence and scores it: start of the
  candidate +12, start of a word (after space `/` `-` `_` `.` `(` `[` `:`) +9, a
  run of adjacent matches +4 each, +1 per character, −1 per character skipped
  inside the span, a length penalty of one point per 8 characters the candidate is
  longer than the query, and +40 for an exact match. `fuzzy_match` returns the
  byte ranges it consumed so a picker can highlight them; `ranked` returns
  `(match, index)` pairs best-first with a stable order for ties. Accents are not
  folded (`cafe` does not find `café`). The scan is a small dynamic program
  (`best_alignment`): it looks for the *best* placement of the query, not the
  first one. The greedy version it replaces could report **no match** for a
  two-word query — `new note` against `New note ctrl-n…` spent its `n` on the
  word start of "note" and then found no `w` anywhere after it. O(query ×
  candidate) with a parents matrix for the walk-back; the length penalty and the
  exact-match bonus are applied outside the DP, so the constants did not change.
  **The field is one widget now.** `crates/app/src/field.rs` holds `Field` (text,
  caret, character-wise editing, the utf-16 translation) and `FieldElement` (the
  box, the text, the caret, and the `ElementInputHandler` registration that has to
  happen during paint). `Prompt` and `Picker` are both `FieldOwner`s, and the
  prompt's key actions are `Field*` actions bound in *both* the `prompt` and the
  `picker` contexts, because they mean the same thing in both.
  **Quick-open (`space f`, `g f` or `:e`; it was `ctrl-o` until the jump chain
  took that key in 2026-10-29).** One row per note: the name leads, the folder it lives
  in is drawn dimmer after it, and the query is ranked against the **whole path**,
  so `no/an` reaches `notes/Another Note.md`. `j`/`k` (and the arrows) move the
  highlighted row, `enter` opens it, escape closes the picker and gives the
  keyboard back to whatever had it. The picker is drawn as a *sibling* of the tree
  and the editor for the same reason the prompt is: gpui enables a context's
  bindings whenever that context is in the focused element's stack, so nested
  inside either one, their `j`/`k` would swallow the letters being typed — which
  is also why `j`/`k` are free to bind inside the picker.
  **Two ranges, not one.** Ranking matches the wide `search` text, but the
  highlight has to land in the `label`, so the label is matched separately and a
  query that only matched the folder part highlights nothing in the name. (The
  first version applied the search-text ranges to the label and panicked on a
  slice boundary — the ranges of one string are not ranges of another.)
  **The list is a window, not a scroller:** 12 rows are drawn from an offset that
  slides to keep the selection visible, so there is no scroll state to own. Rows
  are not clickable yet, and the footer says "n of m matching".
  **Tests:** twelve in `fuzzy.rs`, five in `tests/picker.rs` (open, type, `j`/`k`,
  backspace, escape — including that `j`/`k` in the picker never move the vim
  cursor), and the keymap-shape test now asserts the `picker` context answers
  enter/escape/j/k/arrows and *nothing* for plain letters. Live check: the picker
  renders with the matched characters of the name shaded and the folder dimmed.
- **Window chords, `space f`, the command palette, and an overlay picker — done
  (2026-10-27).**
  **Focus chords.** `ctrl-b` is gone; `ctrl-w h` / `ctrl-w l` move the keyboard to
  the sidebar / the note, which is the shape the planned split view wants. gpui
  parses a multi-stroke binding natively — `KeyBinding::load` splits the keystroke
  string on whitespace — so the chord is literally `"ctrl-w h"` in the `actions!`
  keymap, and `ctrl-w` on its own stays pending (the keymap-shape test asserts the
  prefix arms nothing and the pairs resolve). Both handlers return early while a
  prompt or a picker is open, so a chord typed in the middle of a note name never
  steals the keyboard.
  **`space f` is a vim-engine chord, not a keymap binding.** `space` is already a
  complete motion, and gpui's `dispatch_key` returns as soon as a prefix is armed
  (`if pending { return pending }`), so binding `space` *and* `space f` would make
  a lone space feel dead. Instead `Vim::after_space` is set by a plain space motion
  and the next `f` in normal mode answers `Outcome::QuickOpen`, which the editor
  turns into `window.dispatch_action(QuickOpen.boxed_clone(), cx)`. A count, a
  command-line prefix or a visual selection disarms it, and `enter_insert` /
  `enter_normal` clear it.
  **Command palette (`ctrl-shift-p`, or `:` in normal mode).**
  `workspace/commands.rs` is the list: a `Command` enum, its label, the keys that
  run it, and the `Box<dyn Action>` it dispatches. `open.rs` now carries a
  `PickerTarget` per row — a note path or a command — so one picker serves both.
  A command row closes the picker first and *then* dispatches, at the focused node,
  which is how an editor-only action like `Undo` reaches the editor; gpui's
  `dispatch_action` defers (`cx.defer`), and the next `window.update` in a headless
  test flushes it. `:` works because Linux delivers shift+`;` as the keysym `:`
  with shift dropped (see the GPUI gotchas), so it is bound as `":"` in
  `vim-normal`.
  **What the `ctrl-shift-*` keys are for** (they are in the palette's search text,
  so typing `ctrl-shift-d` in the palette finds Delete): `-n` new folder, `-r`
  rename, `-d` delete, `-c` copy, `-v` paste, `-z` redo, `-p` the palette itself.
  The trace lines that used to show `key="r" control=true` with no action **predate
  the `ctrl+z` → `ctrl-z` keymap fix**, so they proved nothing about the
  compositor. Per `gpui_linux`'s `keystroke_from_xkb`, ctrl+shift+letter should
  arrive as the lowercase key with control *and* shift, which is what these
  bindings ask for — still worth one live re-check with `RUST_LOG=shale=trace`.
  **Layout: the note gets margins, the picker floats.** The middle column is
  `.relative()` with `.px_4().pt_3().pb_2()`, and the picker is painted *after* the
  editor as `.absolute().top_2().left_4().right_4()`. Before that, opening a picker
  inserted a row above the text, which re-wrapped and shifted every line — the
  "jerking" the user reported. `Workspace::note_origin` (test-only) reads the
  painted first line's top and left from the hit-test records, so a test can assert
  that an open picker moves nothing. Careful: `x_for_offset` is **line-relative**
  (always 0 at the line start, which is why the first version of that test failed
  with "got 0px"); `hit_line_x` is the window-coordinate edge. An overlay has to be
  **opaque** or it is unreadable: the picker paints `ui_bg` behind itself, which is
  the cost of not pushing the note down (found by the user, from a screenshot).
  **The margins belong to the note's background (2026-10-28).** The column now also
  carries `.bg(palette.bg)` — the note's own colour — so the padding reads as the
  note's margin rather than a strip of chrome around the text box. Padding *inside*
  the editor's scroll container is the option that was not taken:
  `ScrollHandle::bounds()` is the div's padding box, and `wrap_width` reads it, so
  the lines would be wrapped for a box wider than the one they are painted in. What
  that costs: a click in the margin still belongs to the column and not the note,
  so it does not place the cursor there.
  **Tests:** app 79 (was 71) — six new in `tests/picker.rs` (the palette lists all
  13 rows, `:` opens it, choosing a row runs its command end to end from the prompt
  to a file on disk, a row can open the note picker, `space f` opens quick-open,
  the window chords move focus), one paint test for the margins and the overlay,
  two new fuzzy tests, two new vim tests. Peak RSS unchanged: app 42 MB, core
  5.5 MB, mcp 3.4 MB.
- **Vault search (`ctrl-shift-f`) — done (2026-10-27).** The third picker, and the
  one that forced the widget to change shape.
  **Rows that only exist once you type.** Quick-open and the palette can build
  their rows up front; a search has to read every note, so `Picker` gained a
  second constructor, `sourced`, which is handed a `RowSource<T>` — a closure from
  the query to the rows — and calls it on every keystroke. `rerank` for a sourced
  picker *keeps the source's order*: a search already decided what is worth
  showing and in what order, and re-ranking the hits as a fuzzy subsequence would
  only muddy that. The highlight is different too: a hit is there because the query
  is *inside* the line, so `substring_ranges` marks that substring rather than a
  fuzzy alignment.
  **The payload travels with the row.** A sourced picker changes the number and
  order of its rows on every keystroke, which is exactly when a parallel
  `picker_targets` array goes wrong, so `Picker` is now generic — `Picker<T>` —
  `items` is `Vec<(PickerItem, T)>`, and `chosen()` returns the payload itself.
  `PickerEvent::Choose` no longer carries an index; the workspace reads `chosen()`
  off the entity. `PickerTarget` grew `Hit { path, line }` beside `Note(path)` and
  `Command(command)`. The generic needs `T: Clone + 'static` — gpui's `Render` and
  `Focusable` supertraits require `'static`, which is the first compile error this
  refactor produced.
  **Choosing a hit moves the cursor.** `Workspace::open_note_at` opens the note and
  then `MarkdownEditor::reveal_line(row, cx)`, which is `Buffer::goto_line` plus the
  existing `ensure_cursor_visible`, so the line the row was showing is the line on
  screen. The search reports 1-based lines and the buffer is 0-based, hence the one
  `saturating_sub(1)` at that seam.
  **What a row looks like:** the matched line leads (trimmed, and clipped to 90
  characters with an ellipsis so a long paragraph cannot stretch the overlay), and
  `path:line` follows it dimmer. `MAX_SEARCH_HITS` is 200, so a keystroke stops
  rather than walking a huge vault to the end.
  **Tests:** app 82 (was 79) — three in `tests/picker.rs` (the rows are the hits
  with their line numbers and `j` walks them; choosing one opens the note with the
  cursor on that line rather than at the top; a query nothing matches leaves
  `enter` inert), plus the `ctrl-shift-f` row in the keymap-shape test. Those tests
  need notes with text in them, so `vault_with` writes real files and folds them in
  through `check_vault_now`, the same path the disk watcher uses. Peak RSS 43 MB.
  **Follow-ups:** every keystroke re-reads the vault, which is fine for a demo
  vault and will want the planned database (or a cached index) for a real one; the
  search options (`whole_word`, `case_sensitive`) exist in `shale_core::search` but
  have no UI; the cursor lands at the start of the line rather than on the match;
  and a hit in a note that is open with unsaved edits opens the disk copy, which is
  the same unsaved-edits question the watcher already refuses to merge.
- **Renaming a note rewrites the links to it — done (2026-10-27).** The last piece
  of the file-tree round, and the one Obsidian compatibility actually turns on.
  **Finding the links means resolving them.** Nothing in a vault records which
  notes link to which, so `shale_core::rename::rewrites_for_rename` reads every
  note, extracts its wiki-links and asks `Vault::resolve_link` what each one means
  — the same walk vault search makes. That is why the scan runs against the entries
  from **before** the rename: once the file has moved, the old name resolves to
  nothing and there is nothing to match.
  **Only the name is rewritten.** `WikiLink` grew `stem_start`/`stem_end`, the byte
  range of the target's last path component as written, and `stem_range` cuts it in
  order: stop at the `|` that starts an alias, then at the `#` that starts a
  heading anchor, then keep only what follows the last `/`, then trim the padding a
  writer left inside the brackets. So `[[folder/Target#A heading|read this]]`
  becomes `[[folder/Renamed#A heading|read this]]` — folder, anchor and alias
  untouched, and an embed keeps its `!`. A link to a heading in the same note
  (`[[#heading]]`) has no name, so its range is empty rather than pointing at
  something a splice would overwrite. Getting the anchor cut wrong was the first
  attempt's bug: it spliced over `Target#A heading` and silently dropped people's
  anchors.
  **Resolution decides what counts, with Obsidian's rules.** Two notes named
  `Target.md` in different folders mean a bare `[[Target]]` points at the shortest
  path and `[[notes/Target]]` points at the other, so renaming one rewrites some of
  them and not others, which is exactly right and only falls out of resolving
  rather than string-comparing. Case is folded the same way: `[[target]]` follows
  the rename and takes the new name as the file spells it. Links inside fenced code
  and inline code spans are skipped, because `extract_wikilinks` already skips them.
  **The open note is the one file Shale must not write blind.** With unsaved edits
  the disk copy is not what the user is looking at, so that note is skipped and the
  status names it (`… ; the open note has unsaved edits, so its links were left
  alone`) instead of letting them find out on the next save. When the buffer is
  clean it is updated in place as well as on disk, or the next save would put the
  old links straight back — at the cost of a `set_text`, which parks the cursor at
  the top of the note.
  **Tests:** core 215 (was 209) — two in `markdown.rs` for the stem range, four in
  `rename.rs` (every link form and the code span, the two-notes-same-name case, the
  case-folded link, a rename with no name in it). App 84 (was 82) — a rename through
  the prompt updating another note's file, and the dirty-open-note case. The test
  helper `vault_with` (notes with real text in them, folded in through
  `check_vault_now`) moved to `tests/mod.rs`, since search and tree both need it.
  **Follow-ups:** a *folder* rename leaves the links that spell the folder out
  (`[[folder/Note]]`) alone — a different splice, over the prefix rather than the
  name; markdown links (`[text](Target.md)`) are not rewritten yet; and the scan is
  a full vault read, which the planned database will make incremental.
- **Spellcheck and grammar, from a language server (2026-10-27).** Shale is the
  **client**: `crates/app/src/lsp` starts a server (`harper-ls --stdio` by
  default, `command`/`args`/`enabled` from `[spellcheck]` in `shale.toml`), speaks
  JSON-RPC over its stdin/stdout, and draws what comes back as wavy underlines.
  One server per window, one document open at a time, whole-document sync — which
  is what Harper advertises (`textDocumentSync.change = 1`), and the honest size
  for a single-note editor.
  **Two facts about harper-ls 2.8 are load-bearing.** It sends the client
  `workspace/configuration` (twice) and `client/registerCapability` *before* it
  will process a `didOpen`, so a client that treats server→client requests as
  noise sees no diagnostics, ever — `decide` answers every request, even with
  `null`. And grammar rules stay off unless `initialize` carries
  `initializationOptions.grammarOpacity = "all"`: with the defaults you get spell
  checking only, which is half the feature. With it, `she don't` comes back as
  `PronounVerbAgreement` and a heading in lowercase as `UseTitleCase`.
  **Positions are UTF-16 code units per line; the buffer counts bytes.** An
  accented letter is one unit and two bytes, an emoji two and four, so
  `mapping::offset_of` walks the line in code units and clamps a character past
  the line end rather than running into the next line. A range that cannot be
  placed is *dropped*: a squiggle on the wrong word is worse than none. The
  framing has the same trap — `Content-Length` counts **bytes**, so a framer that
  counts characters desynchronises the stream the first time a note holds an
  accent, which in a markdown vault is the ordinary case.
  **The ranges are buffer offsets all the way to the paint.** `PieceMap::
  rebase_marks` clips and re-bases them onto what a line actually paints, exactly
  as the markdown spans already were, so a note under a heading marker live
  preview hid contributes nothing and a table cell sees only its own. `build_runs`
  applies them last, over any styling the bytes already had, and `RunStyle.spell`
  turns into a wavy `UnderlineStyle`; where a markdown underline and a checker's
  note meet, the squiggle wins. The colour is `Palette::callout_danger` — the
  error red every built-in already has — rather than a new role, which would mean
  twenty palettes and the generator; a `spell` role is the refinement to make when
  a theme asks for one.
  **Debounce, and who tells whom.** `Spell::changed` bumps a revision counter and
  asks 400 ms after the last keystroke, dropping a request a later edit overtook,
  so typing a word is one request rather than one per character. The editor emits
  `EditorEvent::Changed` from `mark_dirty`, which every edit path already passes
  through, so the editor knows nothing about the checker; gpui queues an `emit`
  rather than running handlers inside the update, which is what makes it safe for
  the workspace to read the buffer back from its own handler. Opening a note,
  deleting one and renaming one re-open/close the document, since its URI *is* its
  path.
  **A missing server is a missing feature, not a broken editor.** `Spell::start`
  fails, the window logs one line and carries on with `spell: None`; nothing in
  the editor path assumes otherwise. `Drop` sends `exit` and kills the process — a
  `std::process::Child` that is merely dropped keeps running, which would leave a
  checker behind per window.
  **Verified live** (screenshots of a throwaway vault): `Thier` and `wrogn`
  squiggled, `don't` squiggled from the grammar rule, a whole lowercase heading
  squiggled from `UseTitleCase` (Harper's own range, checked against the server
  directly — not a mapping bug), and the status bar read `4 spellcheck notes`.
  **Tests:** core 216 (was 215) — the `[spellcheck]` defaults and a partial
  section over them. App 112 (was 84 before this round, +19 in `lsp/` and +2 in
  `tests/spell.rs`): the framer (byte-vs-character `Content-Length`, a reader that
  hands over one byte at a time, a bad frame skipped), the mapping (UTF-16 units,
  the clamp, the backwards range, an unplaceable diagnostic), `decide` (a server
  request answered, the handshake recognised), the URI's escapes, and the window's
  two: a server that will not start leaves the editor alone, and the ranges
  survive a painted frame. `line.rs` gained a marks case in `runs_tile_the_line`
  (gpui asserts runs tile the text exactly, so a wrong range panics the frame
  rather than underlining the wrong word) and `a_checker_range_is_a_wavy_underline`.
  **Follow-ups:** ~~no `textDocument/codeAction`~~ and ~~no hover showing *what*
  the complaint is~~ are both done — see the popup bullet below. Still open: no
  diagnostics outside the note
  (nothing else is a document); `isolateEnglish` is off, so code spans and
  frontmatter are checked as prose; and a palette role of its own for the colour.
- **The popup: code actions and hover (2026-10-28).** The checker now answers the
  two questions it could not before: *what is the complaint* and *what can be done
  about it*. Both arrive in one **panel drawn inside the window** — not an OS
  window — over the note, from `crates/app/src/popup.rs` (the widget) and
  `crates/app/src/workspace/popups.rs` (the window's rules).
  **Two ways to ask.** vim's `K` (the engine returns the new `Outcome::Hover`, and
  the editor dispatches `ShowNote` rather than knowing anything about checkers; the
  window binds `K` in the command palette too). Inside a table `K` stays the row
  motion, because the table path answers the key before the lookup can claim it —
  `upper_k_in_a_table_moves_a_row_instead`. And the pointer: each display line
  reports where the pointer is (`EditorEvent::Hovered { offset, line }`, worked out
  from the text that was painted there), and the window opens a panel only when
  that offset is inside a marked range and the editor is in normal mode. Insert
  mode is typing, so the pointer never takes the keyboard then.
  **The way down to a row is not a way away from the word.** A live try found the
  panel vanishing as soon as the pointer moved to click a fix: it hangs *below* the
  word, so the short trip from the word to one of its rows crosses text the checker
  never marked, and leaving a marked word closed the panel. Now, when nothing is
  marked under the pointer, the panel is kept if the pointer is at the height the
  panel was drawn at (`popup_placed`, the bounds the render recorded, then; the
  place is worked out again now, and the height is only one of the two edges — see
  the two bullets below) rather than a
  guess below the line, because near the bottom of the window `snap_to_window`
  draws it above the line instead. Only the height is compared, not the column: a
  marked word near the right end of a long line sits above the space *beside* the
  panel, and walking straight down from it is just as much the way to a row.
  Moving sideways along the line still dismisses it.
  **Only one popup, and it always closes.** The window holds one
  `Option<Entity<Popup>>`; opening another replaces it. A prompt or a picker closes
  it on the way in (they are modal in a way a panel is not), and no panel opens
  while one of them is up. Every exit goes through `close_popup`, which hands the
  keyboard back to whatever had it — `escape`, a chosen row, the pointer leaving the
  word it was opened over (but not on its way down to a row), the checker
  withdrawing its note, another note opening.
  The one path with no window to refocus with (the file watcher) leaves the focus
  in `pending_focus` and the next frame does it through `window.defer`, which is
  why "closing always returns the keyboard" stays true rather than being true
  except when a disk change happens to break it.
  **Anchored to the line, not to a point.** The panel's place is recomputed each
  frame from the display line it belongs to (`popup_place` → `hit_line_bounds`), so
  it follows the note as it scrolls, and returns `None` — no panel — when that line
  has scrolled out of the viewport (`MarkdownEditor::line_is_visible`), instead of
  floating over the sidebar. `popup::panel_size(rows, size)` and the render are
  built from the same constants, so the window's idea of where the panel is cannot
  drift from where it is drawn. gpui v1.25.3 has no `.absolute()/.left()/.top()` on
  `Styled`; overlays are `gpui::anchored().position(point)` with
  `AnchoredPositionMode::Window`, which also keeps the panel inside the window
  (`snap_to_window`) — a last-resort safety net now, since `popup_place` already
  keeps the panel inside and the click corridor is built from its answer.
  **The notes live on the window.** `Workspace::checker_notes` keeps the
  `Diagnostic`s the server published (it used to keep only their count), so `K` and
  a resting pointer can find the note under the cursor **without asking the server
  anything** — which is what makes the whole panel testable headlessly, with no
  `harper-ls` in sight (`set_checker_notes` in tests). It also means the answer
  arrives for a word the server already described, so `K` works while the server is
  still thinking.
  **Harper's seven offers, and the shapes they come in.** `textDocument/codeAction`
  for a spelling diagnostic returns **seven** items in **two different shapes**:
  three `CodeAction`s (`title`, `edit.changes`, and a `command` that is an
  *object*) and four bare `Command`s (`title`, and a `command` that is a *string*
  with the arguments one level shallower) — `HarperIgnoreLint`,
  `HarperAddToUserDict`, `HarperAddToWSDict`, `HarperAddToFileDict`.
  `mapping::command_of` tells them apart by exactly that. An edit whose URI is not
  the open document is dropped, as is an item with no title or nothing to do.
  `context.diagnostics` is sent **empty on purpose**: Harper re-lints the range
  itself and ignores what the client echoes (read from its `generate_code_actions`).
  Applying a row writes the edits into the buffer as **one undo group**
  (`MarkdownEditor::apply_edits`, last edit first, `mark_dirty` so the checker is
  told through the usual path) and *then* runs the action's command, which is the
  spec's order. Note what that means on disk: `HarperRecordLint` makes Harper write
  its own stats file, and `HarperAddTo*` writes a dictionary — the user asked for
  it by choosing the row, but it is the server writing outside the vault.
  **`textDocument/hover` is not implemented by Harper 2.8** — probed live, it
  answers `-32601 Method not found`. So the panel's body comes from the
  diagnostics we already hold rather than a hover request. A hover request is worth
  sending only to a server that advertises `hoverProvider`; that is the follow-up.
  **A bug the logs could not show:** `receive` dropped the answered id from
  `pending` *before* `decide` looked, so every code-action answer looked like a
  request we never sent and was discarded silently — the panel opened with its
  message and no rows, and nothing was logged. `decide` reads an answer *against*
  the outstanding request, so the id has to be settled afterwards; pinned by
  `an_answer_is_read_before_its_request_is_settled`.
  **gpui notes for this round.** `Styled` has `font_family`, not `text_font`; a
  `TextRun` carries a `Font` but **no size** — the size comes from the surrounding
  text style, which is why the panel sets `font_family`/`text_size` once and lets
  its rows inherit. A row list built with `.id(...)` is `Vec<Stateful<Div>>` and
  goes in with `.children(rows)`. `HitLine::offset_for_x` is measured **from the
  line's left edge**, while a mouse event's position is a **window** coordinate:
  `offset_at_pointer_x` subtracts the line's left edge, and the two spaces are named
  separately so the next person does not mix them. In tests,
  `VisualTestContext::simulate_mouse_move(point, button, modifiers)` drives the real
  hover path, and `Entity::read_with(cx, f)` takes a closure (there is no bare
  `read_with(cx)`).
  **Verified live** (throwaway vault, screenshot): the panel over `Thier` rendered
  opaque with its border, the message clipped to one line with `SpellCheck` dimmed
  after it, and all seven offers listed with the first highlighted; the status bar
  still read `2 spellcheck notes`. Applying a row was **not** verified live — there
  is no key-injection tool allowed here — but `choosing_an_offer_rewrites_the_note`
  covers it headlessly, including that one `u` undoes the whole fix.
  **Tests:** core 218 (was 216) — `K` outside a table asks for the note and moves
  nothing, `K` inside one moves a row. App 135 (was 112): `lsp/` gained the fix
  mapping (a quickfix carrying its edit and its command, a bare command carrying
  neither edit, an edit to another document dropped, positions round-tripping
  through bytes, the ordering test above) and `tests/popup.rs` has sixteen: `K`
  opens the right note, `K` on a plain word opens nothing, a second question
  replaces the panel, `escape` closes it *and* returns the keyboard (proven by the
  next `x` deleting a character), a picker closes it, a chosen offer rewrites the
  note as one undo step, an offer with no edit still closes the panel, the pointer
  opens and closes it, hovering while typing says nothing, a `K`-asked panel
  outlives the pointer, the pointer can walk from the word down onto the panel —
  including from a word beside the panel rather than above it — a withdrawn note
  takes the panel with it, another note ends
  it (and the deferred refocus gives the keyboard back), and the panel follows its
  line off screen.
- **The pointer ends a panel at *both* edges (2026-10-28).** Reported live: the
  panel vanished when the pointer moved up off the word but never when it walked
  away below the panel, so it sat there until `escape`. The reason is that nothing
  under the panel reports a mouse move: the panel swallows the moves over its own
  rows, and below it there may be no text at all (a short note, a panel hanging
  past the last line), so no `EditorEvent::Hovered` ever arrived to close it. The
  **note column** now has an `on_mouse_move` (render.rs) covering the empty space
  as well as the text, and `Workspace::pointer_moved` dismisses a pointer-opened
  panel once the pointer is more than `DISMISS_LEEWAY` (14 px) past the panel's
  bottom edge. The leeway is what keeps the trip from the word down onto a row
  alive — that trip is the whole reason the rows are there.
  - Both places that ask where the panel is (`pointer_on_panel` and
    `pointer_moved`) call `popup_place(cx)` — working it out again from the anchor
    line's painted bounds — instead of reading `popup_placed`, which is last
    frame's answer. That matters because gpui bubbles a mouse move from the
    deepest hit element outwards: the line's handler runs first and may have just
    moved the panel to a new word, and a stale place would have dismissed the
    panel the pointer was now standing on.
  - Only the panel's **outer** edge is decided there. A panel that flipped above
    its line is walked away from upwards, so watching its bottom edge would close
    it while the pointer is still on its own word (see the shared scroll model
    bullet below). Everywhere else the line the pointer is over still answers,
    which is what lets a panel follow the pointer from word to word; a `K`-asked
    panel is untouched by any of it (`popup_from_pointer`).
  - **Tests:** app 148 (was 135) — `the_panel_ends_when_the_pointer_walks_off_its_bottom`
    (4 px past the edge keeps it, 60 px ends it) and
    `a_panel_asked_for_with_k_survives_the_pointer_leaving_below_it`.
- **One height and scroll model for the panel and the picker — done
  (2026-10-28, P0.4 / parked #2, #3).** `crates/app/src/list.rs` is the whole
  model: `window_start(selected, total, visible)` slides the window the *minimum*
  needed to keep the selection on screen and never past the end of the list
  (`start = min(selected - (visible - 1), total - visible)`), and `window(...)`
  turns that into a `Range`. The popup panel and the picker both ask it.
  - **The panel:** `popup::VISIBLE_ROWS` is 8 and `Popup::drawn()` — the rows it is
    actually painting — is the single source of truth: the render iterates it,
    `popup_place` builds the panel's height from it (`panel_size(drawn.len(),
    size)`), and the click corridor is built from the same answer. Before this the
    render drew every row, so the panel grew with the list and harper's eighth
    offer fell off the bottom of the window.
  - **Row numbers stay absolute** (`n + 1` across the drawn window), so the digit
    `3` always means the row printed `3.` even after the list scrolled. A digit can
    only choose a row that is on screen, which is what a number on the screen ought
    to mean; `j`/`k` are how the rest are reached.
  - When the list is longer than the panel, the dim code slot at the bottom reads
    `{code} · {total} offers`, so eight offered and five shown is visible rather
    than looking like a mistake.
  - **The panel flips above its line** when it would not fit below it:
    `popup_place` returns `PlacedPopup { bounds, below }`, and the edge that ends a
    panel is the one *away* from the note (`below ? bottom + LEEWAY : top - LEEWAY`).
    Watching the bottom edge of a flipped panel closed it the moment the pointer
    moved down onto its own word — the word sits just under the panel — and the
    close was invisible, because the same mouse move reopened the panel on that
    word. That is why the test checks that a scrolled selection survived rather
    than just that a panel is up.
  - **The picker:** `RANK_LIMIT` 200 → 1000. A quick-open that silently dropped
    matches was the reported failure; ranking 1000 rows costs nothing and the
    window still draws 12. `VISIBLE_ROWS` stays **12** — letting it follow the
    window height needs a measured row height (rows are `line_height(size)` plus
    the ~4 px of `py_0p5` padding), which is deliberately not done yet. Mouse-wheel
    scrolling is also not done.
  - **Tests:** app 174 (was 164) — `list::tests` (3),
    `a_long_list_of_offers_does_not_grow_the_panel`,
    `the_panel_scrolls_to_follow_the_keyboard`,
    `scrolling_the_list_does_not_move_the_panel`,
    `a_digit_chooses_the_row_it_names`,
    `a_panel_near_the_bottom_of_the_window_goes_above_its_line`,
    `a_flipped_panel_is_walked_away_from_upwards`,
    `a_big_vault_is_not_truncated_at_the_old_cap`.
- **An overlay owns the pointer it covers (2026-10-28).** Reported live: with the
  palette open, moving the mouse over a word the checker had marked opened a harper
  panel *underneath* the list — two panels at once, neither answering for the other
  — and clicking the tree or the note left the palette up.
  - **gpui's hit test does not stop at an overlay.** `Window::hit_test` walks
    `window.hitboxes` in reverse paint order and keeps every hitbox that contains
    the point, stopping only at one whose behavior is `HitboxBehavior::BlockMouse`
    (`.occlude()`) or `BlockMouseExceptScroll` (`.block_mouse_except_scroll()`). A
    plain overlay div is `Normal`, so the line under it is in the chain and its
    `on_mouse_move` fires: that is how the note answered the pointer *through* the
    picker, and why the note's IBeam showed through the panel.
  - **`.occlude()` on the overlay wrapper** (the picker's and vim's command line, in
    `workspace/render.rs`) is the fix, plus the same rule stated where it cannot be
    forgotten: `pointer_hovered` returns while a picker or a prompt is open, which
    also covers a prompt in the sidebar, which does not occlude the note.
  - **A click off an overlay closes it.** The window's root has an
    `on_mouse_down(Left)` that calls `Workspace::dismiss_overlays`
    (`workspace/open.rs`), which closes the picker and the command line. The click
    still acts on what it landed in — a tree row is reached, the cursor moves into
    the note — which is what the user asked for, and is not a swallowed click.
  - **The sidebar's prompts are exempt on purpose**: they are part of the sidebar's
    layout rather than a panel over the note, and a name half typed into a rename is
    work the user has not finished. Tested both ways.
  - **Redundant by design, and measured as such.** `.occlude()` on the wrapper also
    excludes the *window's own* hitbox, so the panel's own
    `on_mouse_down(… stop_propagation)` is not what saves a click inside the panel
    by itself: either one alone is enough, and `clicking_inside_the_picker_keeps_it`
    fails only with both removed. Both are kept so the rule does not depend on how
    the occlusion is spelled.
  - **Tests:** app 180 (was 174) — five in `tests/picker.rs` (a click off the picker
    closes it; a click in the sidebar closes it; a click inside it does not; a click
    off the command line closes it; a click on the note keeps a sidebar prompt) and
    one in `tests/popup.rs` (`the_note_under_the_picker_does_not_answer_the_pointer`).
- **`:` is a command line, not the palette (2026-10-28).** The user asked for vim
  aliases (`e` open, `q` quit, `w` a no-op because "we autosave") and separately
  noticed that a fuzzy palette would turn `:w` into whatever ranks best for the
  letter `w`. So the two entry points are split: **`ctrl-shift-p`** is the fuzzy
  list, **`:`** is a one-line field whose word is matched exactly by
  `crates/app/src/ex.rs` — `w`/`write`, `q`/`quit`, `wq`/`x`/`xit`/`exit`,
  `e`/`edit`/`open`, `harper on|1|off|0` (also `spellcheck`/`spell`),
  `theme [name]`, and anything else reports `unknown command: <word>` and runs
  nothing. The line is a `PromptKind::Command` prompt, drawn at the **bottom of the
  note** rather than in the sidebar with the prompts that name a note, and it
  closes before the command runs, so the keyboard is back in the note and a command
  that opens a picker takes it from there exactly as the key would have.
  - **Shale does not autosave** — the user's assumption was wrong, so `:w` is a
    real save (free when the note is clean) rather than a no-op, and `:q`, `:wq`
    and `ctrl-q` all go through `Workspace::quit`, which writes a dirty note first
    and refuses to close if the write failed. (Real autosave came later, with
    P0.2 — and `:w` stayed a real save through it, for this reason.)
  - `s` had no binding at all in normal mode, so the `space s` chord could not
    reach the vim engine. It is bound to `VimS` now and the engine decides: after a
    plain `space` it is `Outcome::SearchVault`, otherwise it is unhandled and does
    nothing (vim's `s` — substitute — is still not implemented).
  - The leader now has two chords, `space f` (quick-open) and `space s` (vault
    search), both in `shale_core::vim` because `space` is also the right motion and
    a keymap prefix would hold every space. `:e` is the third way to quick-open.
- **Changing the theme without a restart (2026-10-28).** A palette is one
  `Rc<Palette>` shared between the window and the editor, so switching is
  replacing the pointer and repainting: `workspace/themes.rs` does it for the
  command palette's *Change the theme*, for `:theme <name>`, and for a preview.
  - **Preview on highlight.** `PickerEvent::Highlight` is emitted whenever the
    highlighted row changes — `j`/`k`, a typed character re-ranking the list, or
    the pointer resting on a row — and the window applies the theme that row names.
    The picker's own palette is updated too (`Picker::set_palette`), because a
    panel that stays dark while previewing a light theme hides the thing being
    previewed. `theme_backup` holds the palette the picker was opened from, and
    `close_picker` puts it back, so `escape` means "not that one" and choosing a
    row (`enter` **or a click**) keeps it.
  - Pickers are clickable now: a row follows the pointer (`hover_row`) and a click
    is `enter`. That is what makes the preview usable with a mouse, and it is the
    same mechanism, so the mouse and the keyboard cannot disagree about what would
    be chosen.
  - `shale_core::theme::theme_names(vault_root)` lists the vault's own
    `.shale/themes/*.toml` stems, so a custom theme is a row too. Every path goes
    through `palette_for`, so an alias (`catppuccin-mocha`, `tokyo-night-dark`) and
    a vault file resolve exactly as they do at startup.
  - **Not done:** the choice is not written back to `shale.toml` (parked), and the
    theme is not remembered across restarts except through the config.
  - **Tests:** `ex.rs`'s own four (the aliases, both spellings of yes and no, a
    bare `harper` being a report rather than a guess, an unknown word being named
    not guessed), `tests/commands.rs` (`:w` reaches the disk, an unknown word runs
    nothing and leaves the note unsaved, `:e` opens the picker, `:theme` switches
    and a bad name does not, `:harper off` when there is no checker), and
    `tests/picker.rs` (`:` opens no list, `space s` opens the search, and the theme
    picker previews on `j`, reverts on `escape` and keeps on `enter`).
  - **Not verified live:** the preview and the click-to-choose path are headless
    tests only. Worth a look in a real window, especially whether the preview
    repaint feels instant.
- **More theme colours — done (2026-10-28): 29 roles → 53.** Every borrowed
  role listed below now has its own, and the palette has headroom for the goals
  that are still on the list (tabs, splits, graph view, tree-sitter code blocks,
  the prompt field, cursorline). Twenty-four new roles, in `Palette` order:
  `cursor_line_bg`, `spell`, `code_text`, `code_comment`, `code_keyword`,
  `code_string`, `code_number`, `code_function`, `code_type`, `code_const`,
  `code_operator`, `ui_fg`, `ui_dim`, `ui_field_bg`, `ui_active_border`,
  `ui_tab_bg`, `ui_tab_active_bg`, `popup_bg`, `popup_border`, `popup_hover_bg`,
  `graph_node`, `graph_node_active`, `graph_edge`, `graph_text`.
  - **Painted now:** `spell` (the checker's wavy underline, no longer
    `callout_danger` — a spelling note is a remark, not an error), `popup_bg` /
    `popup_border` / `popup_hover_bg` (the panel is its own surface, so a theme
    can make it read differently from a picker), `ui_fg` (status bar and every
    picker/panel label), `ui_dim` (picker hints, the prompt label, the panel's
    source line — chrome's quiet text, distinct from the note's `dim`),
    `ui_field_bg` (the picker and prompt input, no longer `code_block_bg`), and
    `code_text` (fenced code text in `RunStyle::for_style`, which is the hook a
    tree-sitter layer extends per token).
  - **Reserved but not painted yet** — said so in the struct's doc comment:
    `code_comment`/`code_keyword`/... (tree-sitter), `graph_*` (graph view),
    `ui_tab_bg`/`ui_tab_active_bg` (tabs), `cursor_line_bg` (cursorline),
    `ui_active_border` (the focused pane's border, for splits). They are filled
    and readable today, so painting them later is a one-line change, not a
    palette change.
  - **Contrast is judged per surface, not against `bg`.** The readability test
    and `theme_gen.py`'s `FLOORS` both carry `(role, surface, floor)` triples:
    body roles 4.5 on `bg`, code tokens 2.0 on `code_block_bg` with `code_text`
    at 4.0, chrome text 4.5 on `ui_bg`, `popup_border` 1.2 on `popup_bg`,
    `graph_edge` 1.1 on `bg`. `PAIRS` covers the role-on-role cases:
    `ui_status_bg`/`ui_fg` 4.5, `ui_field_bg`/`ui_fg` 4.5,
    `ui_tab_active_bg`/`ui_fg` 3.0, `popup_bg`/`ui_fg` 4.5,
    `popup_hover_bg`/`ui_fg` 3.5, `cursor_line_bg`/`fg` 4.0 and
    `bg`/`cursor_line_bg` 1.05 (the tint must be visible without being loud).
    Three floors had to be relaxed because they were *jointly* unsatisfiable:
    a panel 1.2:1 from `bg` **and** 4.5:1 text on it is impossible for the light
    flavours (hence panel-vs-bg 1.1 and a dedicated `ui_fg`), 4.5 for text on
    `cursor_line_bg` fails Solarized by its own tone table (hence 4.0), and 2.5
    for code tokens fails Rosé Pine Dawn's gold and Latte's yellow — the rule is
    to keep upstream's colours rather than invent ones that clear a number.
  - **Role mapping now has an authority**: `refs/catppuccin/style-guide.md`
    (with `refs/catppuccin/palette.json`, v1.8.0) is the only published style
    guide among the eight families, so Catppuccin's rows decide which colour
    plays which role — Cursor Line = Text @10%, Active Border = Lavender,
    Comments = Overlay 2, Functions = Blue, Types = Yellow, Constants = Peach,
    Operators = Sky. Where a family has its own upstream *syntax* theme (Tokyo
    Night's README tokens, Gruvbox's highlight groups, Nord's four documented
    groups, Dracula's accent meanings, Solarized's accent meanings, One's eight
    hues, Rosé Pine's role names) that theme wins for `code_*`. Obsidian's
    palettes are **not** a source.
  - All 20 built-ins and `DARK`/`LIGHT` are filled: `theme_gen.py`'s eight
    family tables gained the 24 roles, `ThemeFile` gained 24 `Option<u32>`
    fields, so a vault theme file can set any of them. The generator prints
    every ratio and reports `0 problem(s)`; running it plus `cargo fmt --all`
    reproduces the seven generated modules byte for byte.
  - **Adding a role is still not one line**: `Palette` (+doc comment), the
    struct/FIELDS order in the generator (every background must come before the
    roles judged against it), `ThemeFile`, the eight family tables, `FLOORS` /
    `PAIRS`, and the readability test. Do all of it in one pass.
- **A round of live feedback: the panel's cursor, a picker you can type in, and
  `:harper on` (2026-10-28).** Four things found by using it.
  - **The pointing hand.** The panel's and the picker's rows are clickable, but the
    cursor over them was the note's IBeam: the editor's root sets
    `.cursor(CursorStyle::IBeam)` (`editor/render.rs`) and the panels are drawn
    *over* the note rather than inside it, so nothing of their own said otherwise.
    gpui resolves the cursor per hitbox, last-painted-first — `Frame::cursor_style`
    folds `cursor_styles` in reverse and takes the first hovered request — so
    `.cursor(PointingHand)` on each row and `.cursor(Arrow)` on the popup's root is
    the whole fix. Two things worth knowing: a div only gets a hitbox (and only
    then reports a cursor) if it has an id, a listener, `track_focus`, or a cursor
    (`Div::should_insert_hitbox`), which is why the popup's root works; and the
    picker's root is deliberately left alone, because its field sets no cursor of
    its own and the note's IBeam showing through a text field is the right answer.
  - **A second marked word under the panel.** Reported live: with warnings on two
    consecutive lines, walking down from the upper word to one of its rows closed
    the top panel and opened the lower one mid-click. The strip between a line and
    its panel belongs to the line *below*, so when that line is marked the hover
    path reopened the panel there. `pointer_hovered` now refuses to reopen while a
    pointer-opened panel occupies the band the pointer is in — the same
    `pointer_on_panel` band that keeps a trip over *unmarked* text alive. Inside the
    height the panel occupies the pointer is still travelling to a row, not asking
    a new question. Pinned by `a_marked_word_under_the_panel_does_not_move_it`,
    which reproduces the report exactly: without the guard the panel's message
    becomes the lower word's.
  - **`j`/`k` type in a picker; the arrows move the row.** The user wants to be able
    to type those letters, and a picker is a text field first. Its keymap now binds
    only `enter`, `escape`, the field keys and `up`/`down`; `j`/`k` stay bound in
    the popup, which has no field to type into. `j_and_k_are_typing_in_a_picker`
    types `json` into quick-open (with `j` bound, a note called `json.md` cannot be
    reached by its name), `the_arrow_keys_move_the_highlight` keeps the motion, and
    `tests/keys.rs` asserts both halves at the keymap level.
  - **`:harper on` left the note unchecked**, the log repeating `spellcheck
    diagnostics count=0`, until the note was closed and opened again.
    `set_checker(true)` starts a server and hands it the note on screen in the same
    breath, so `textDocument/didOpen` was written before the `initialize` answer
    arrived. Probed against harper-ls 2.8 directly: with the `didOpen` sent early
    the server answers `initialize` and then says *nothing at all*; sent after the
    answer it publishes its diagnostics. So the open is **staged** until the
    handshake is answered, and the answer sends `initialized` (the protocol's other
    half, and what Harper does its follow-up questions on) followed by exactly one
    `didOpen` carrying the *newest* text at the version the note has reached by
    now. A `didChange` for a document the server never saw is not sent, and closing
    a note it never saw sends no `didClose`; `fixes_at` refuses to ask before the
    handshake for the same reason.
    - That state machine now lives in `lsp/document.rs` (`Document`: `opened`,
      `changed`, `closed`, `handshake`, each returning the frames to write), so the
      ordering is tested as data. It could not be tested through `Spell`:
      `Spell::start` spawns a reader thread, and gpui's `TestScheduler` panics
      ("Your test is not deterministic") when that thread wakes a gpui task from
      outside the test thread — the same hazard the harness already dodges by
      turning `[spellcheck]` off.
  - **The theme picker opens on the theme in use.** Its row is rotated to the front
    and its detail says `built-in · now`, so the row the picker opens highlighted is
    the palette the window is already drawn in and the preview matches the screen
    the moment it opens. Rotated rather than sorted (the rest of the list stays in
    the documented order), and matched on the *resolved palette* rather than the
    name, because one palette is reachable by more than one name (an alias, a
    `-dark` suffix, a vault file that copies a built-in).
  - **Tests:** app 154 (was 148) — the panel/second-word case, the picker typing
    case, and four in `lsp/document.rs` (open before the handshake, open after,
    closing a note the server never saw, closing one it holds). core 220 and mcp 6
    unchanged; peak RSS unchanged. **Not verified live:** the cursor shape (no
    headless assertion for `Frame::cursor_style`) and the theme preview.
- **A callout's marker is markup, not prose (2026-10-28).** Reported live: `info`
  and `warning` came back underlined "despite being required for the callouts to
  work". Probed harper-ls 2.8 directly: it answers `SentenceCapitalization` over
  exactly the type name (`> [!info]` → line 0, units 4..8), reading the header as
  the start of a sentence. So `shale_core::mdstyle::callout_headers(text)` now
  answers which byte ranges are a callout's `[!type]` header — brackets, type name
  and Obsidian's `-`/`+` fold marker — walking the same open/closed state as
  `style_spans`, because consecutive blockquote lines are **one** box: a second
  header inside an open callout is body text, and a checker may still speak about
  it. `lsp::mapping::diagnostics` drops a note that falls *entirely* inside such a
  range and keeps one that only touches its edge, since then part of the note is
  about the title or the body, which are prose the user wrote.
  - **Tests:** core 223 (was 220) — the ranges, only-a-real-headers-opens-a-box, a
    header inside an open box is body text. App 155 (was 154) — a marker's note
    dropped while the body's misspelling is kept.
  - The same trick is available for anything else the checker misreads as prose.
    Known next: code spans and frontmatter, which are checked today because
    `isolateEnglish` is off; a `Style`-driven "is this markup" question would
    cover both, and would want the ranges computed once per document rather than
    once per publish.
- **Autosave — done (2026-10-28, P0.2 / parked #8).** Two new settings,
  `editor.autosave` (default **on**) and `editor.autosave_after_ms` (default
  **2000**). The shape is a *debounce*, not a throttle: every `EditorEvent::Changed`
  calls `Workspace::queue_autosave`, which drops the parked [`Task`] (stopping its
  timer) and parks a new one, so a burst of typing is one write after the typing
  stops. A `u64` sequence number is the belt to that brace: a timer that had
  already woken, before its `Task` was dropped, is refused by the `update` because
  the sequence moved. `Workspace::autosave` is the single entry point and checks
  `editor.autosave` **there**, not only where the countdown is parked — a gate in
  `queue_autosave` alone let the blur write with the setting off, which the
  `autosave_off` test caught.
  **On blur:** `attach_window` adds `cx.observe_window_activation`, and saves when
  `!window.is_window_active()`. **On quit** the old guarantee still holds — `:q`,
  `:wq` and `ctrl-q` write a dirty note first — and `quit`'s comment says so.
  **On close, there is a hook — and it is per-window, not app-level.**
  `Window::on_window_should_close(cx, |window, cx| -> bool)` (gpui
  `src/window.rs:6870`) is the one that matters: on Wayland it is
  `xdg_toplevel::Event::Close` that calls it
  (`gpui_linux/src/linux/wayland/window.rs:1282`), and returning `false` vetoes the
  close. `attach_window` registers it, writes a dirty note through `save` (not
  `autosave` — see above), and returns whether the note is now clean, so an
  unwritable note keeps its window open exactly as `:q` refuses to quit. Zed uses
  the same hook for the same reason (`crates/zed/src/zed.rs:493`).
  The two app-level hooks are the wrong tools here, and it is worth knowing why:
  `App::on_window_closed` (`src/app.rs:2751`) fires *after* `cx.windows.remove(...)`
  — its own doc says "the window is no longer accessible" — and `App::on_app_quit`
  runs from `App::shutdown()` (`src/app.rs:1157`, driven by `platform.on_quit`) with
  `SHUTDOWN_TIMEOUT` of 200 ms. Both hand you `&mut App` with no window, and by
  then the window's root view has been dropped, so reaching the buffer from either
  would mean holding a strong `Entity<Workspace>` somewhere outside the window.
  `on_window_should_close` still has the window, which is why the write is easy.
  Also worth knowing: Shale never sets `quit_mode`, so `QuitMode::Default` means
  the app quits when the last window closes on non-macOS (`src/app.rs:3182`) — a WM
  close really is an exit, not just a window going away.
  **Test harness:** `VisualTestContext::simulate_close()` calls the registered
  `should_close_handler` and returns its boolean, so both halves (write-then-close,
  and refuse-the-close) are testable. It does not remove the window, so the test can
  still assert on the buffer afterwards.
  **Test gotcha worth remembering:** gpui's test platform opens a window *without*
  activating it, and `VisualTestContext::deactivate_window` only sends the blur to
  the window it believes is active — so a blur test must call
  `window.activate_window()` first. Second gotcha: `advance_clock` lives on
  `BackgroundExecutor`, and calling it from inside `cx.update(...)` re-enters the
  app and panics with `RefCell already borrowed` (`async_context.rs:66`); take
  `cx.executor()` from the `TestAppContext` *before* building the
  `VisualTestContext`. A simulated `timer` also needs `run_until_parked` after the
  clock moves.
  **The dirty indicator already existed** — a `●` in the status bar (`render.rs`),
  uncoloured and undocumented — so this upgraded it rather than adding a second:
  it is now its own element in the accent colour, and `save_indicator` is the one
  place that decides. It is the autosave's whole report; a successful autosave
  prints nothing to the bar, because a message every two seconds of quiet would
  bury everything the bar is for. Only a *failed* write says anything.
  `:w` stays a real save: a literal no-op would lose work for anyone running with
  `autosave = false`.
- **Module sizes.** `editor.rs` and `main.rs` both passed the 1000-line mark in
  `AGENTS.md`, so they are now directories: `editor/{mod,wrap,render,actions,input}.rs`
  (a submodule can reach `MarkdownEditor`'s private state because they are all
  descendants of `editor`; anything one sibling calls on another is `pub(super)`)
  and `tests/{mod,keys,paint}.rs`. `mdstyle.rs` passed it too and is now
  `mdstyle/{mod,block,inline}.rs` (450 / 398 / 277): `mod.rs` holds `Style`,
  `CalloutKind`, `StyleSpan`, the line walk and the tests, `block.rs` classifies
  each line, `inline.rs` styles the text inside it. `main.rs` passed it again
  with the file tree, and is now `main.rs` (122) + `acts.rs` + `workspace/`.
  **The three that passed the rule are directories now (2026-10-28, P0.3).**
  `vim.rs` (2397) is `vim/{mod,motions,operators,tables,visual}.rs` with the
  tests in `vim/tests/{mod,motions,tables,visual,chords}.rs`: `mod.rs` keeps the
  vocabulary (`Mode`, `Pending`, `Operator`, `Outcome`, the register, `Key`) and
  the top-level dispatch (340), `motions.rs` is the normal-mode state machine
  including the pending `g`/`f`/`i`/`z` prefixes (350), `operators.rs` is
  `d`/`c`/`y` with the text objects and the register (186), `visual.rs` is `v`/`V`
  and the selection (198), `tables.rs` is the table commands and the cell
  stepping (205). `buffer.rs` (1786) is `buffer/{mod,lines,folds,display,motions,words,edits}.rs`
  with the tests in `buffer/tests.rs` (606): the struct, the cursor and the
  selection in `mod.rs` (144), then row geometry (85), the closed-fold set and
  its cursor rules (145), the soft-wrap display model (109), the cursor motions
  (271), words and paragraphs (183), and the edits with the undo history (222).
  `theme/mod.rs` (1270) is `theme/{mod,builtins}.rs` plus `theme/tests.rs` (444):
  the palette literals Shale ships are `builtins.rs` (187), and `mod.rs` kept the
  `Palette` type, `apply`, the name lookup, `callout_accent`, the theme-file type
  and the loader (656).
  **What a split costs:** only the calls that cross a submodule boundary become
  `pub(super)`. A submodule can always see its ancestors' private items, which is
  why the shared helpers (`repeat`, `char_range`, `clamp`, `Snapshot`) stay in the
  parent, and why the vocabulary stayed private to `vim::` — nothing outside the
  module gained reach. Splitting a `mod tests { … }` block the same way works,
  but note that a child test module's `use super::*` reaches the parent's own
  `use`s, so the extra `use crate::vim::*` lines are dead weight.
Largest files now (2026-10-30, after Phase 0's module splits; what the DB spine
  changed is spelled out after the list):
  `tests/popup.rs` 1104, `line.rs` 1086, `workspace/mod.rs` 1050,
  `graph/sim.rs` 908, `editor/mod.rs` 857, `tests/paint.rs` 806, `vault.rs`
  750, `graph/quadtree.rs` 719, `buffer/tests.rs` 701, `lsp/mod.rs` 687,
  `tests/picker.rs` 672, `picker.rs` 661, `theme/mod.rs` 656, `table/edit.rs`
  640, `tests/motions.rs` 622, `editor/render.rs` 612, `graph/index.rs` 602,
  `table/mod.rs` 590, `mdstyle/object.rs` 573, `tests/tree.rs` 547,
  `mdstyle/mod.rs` 538, `lsp/mapping.rs` 496, `graph/proj.rs` 491,
  `graph/geom.rs` 488, `preview.rs` 475, `tests/keys.rs` 474,
  `workspace/edits.rs` 468, `theme/tests.rs` 444, `workspace/popups.rs` 435,
  `mdstyle/block.rs` 432, `editor/wrap.rs` 431, `markdown.rs` 416,
  `graph/hues.rs` 411, `config/mod.rs` 405, `vim/tests/objects.rs` 399,
  `vim/mod.rs` 391, `vim/tests/tables.rs` 389, `vim/tests/motions.rs` 388,
  `tests/search.rs` 385, `workspace/render.rs` 381, `tests/views.rs` 380,
  `editor/actions.rs` 370, `vim/motions.rs` 368, `field.rs` 353,
  `theme/catppuccin.rs` 352, `workspace/open.rs` 352, `vim/tests/chords.rs`
  339, `fold.rs` 332, `popup.rs` 331, `config/edit.rs` 327, `fuzzy.rs` 324,
  `mdstyle/quotes.rs` 320, `lsp/wire.rs` 308, `tests/commands.rs` 298,
  `theme.rs` 296, `main.rs` 294, `mdstyle/inline.rs` 293, `prompt.rs` 280,
  `buffer/edits.rs` 278, `tests/autosave.rs` 269, `table_view.rs` 268,
  `tests/jumps.rs` 267, `continuation.rs` 265, `lsp/document.rs` 257,
  `mdlayout.rs` 254, then `tests/quotes.rs` 238, `rename.rs` 195,
  `workspace/jumps.rs` 184, `workspace/themes.rs` 176, `acts.rs` 172,
  `workspace/commands.rs` 168, `ex.rs` 158, `workspace/views.rs` 68.
  The graph track's own largest are `graph/sim.rs` 908
  and `graph/quadtree.rs` 719; that tree is the other agent's to split.
  **Since then (2026-10-31, the DB spine):** `db/index.rs` 899 is new — the indexer,
  of which 330 lines are its own tests — and is the vault's largest core file.
  `workspace/mod.rs` is 855 → **949** (the `db` field, opening it, and the four call
  sites that report a write), `workspace/edits.rs` 468 → 486, `config/mod.rs` 405 →
  458 (the `[index]` section), `ex.rs` 158 → 250, `db/mod.rs` 332, `db/schema.rs` 208,
  and new `workspace/index.rs` 179 and `tests/index.rs` 193. **P1.5 the same day:**
  new `atomic.rs` 193 (90 of them its own tests), `workspace/exit.rs` 62 and
  `tests/exit.rs` 99; `db/mod.rs` 332 → 350, `config/edit.rs` down to 313 (it lost
  its private writer). **P1.6 the same day:** new `db/backup.rs` 251 (100 of them
  its own tests), `workspace/index.rs` 179 → 238. **P1.8 the same day:** new core
  `session.rs` 167, `workspace/session.rs` 147, `tests/session.rs` 190 — and
  `workspace/mod.rs` crossed the rule at 1011 on the way, so the planned split
  landed: `bar.rs` 61 now holds the bar's segments and `STATUS_TTL`, and
  `workspace/mod.rs` is back to **962**. The file to watch is now
  `editor/mod.rs` **991**: the next thing that wants to land in it is a split,
  not a method.
  **Nothing is over the rule (2026-10-30).** The three that were — `tests/popup.rs`
  1104, `line.rs` 1086, `workspace/mod.rs` 1050 — split as planned: `line/`
  `{mod,runs,tests}.rs` 775/156/208, `tests/popup/` `{mod,keyboard,pointer}.rs`
  256/414/450, and `workspace/mod.rs` 855 with its 27 test-only accessors in
  `workspace/testhooks.rs` 211. What a split costs, in visibility: `line/runs.rs`
  needed `pub(super)` on `build_runs`, `cell_styles`, `LineStyles` **and its
  fields** (the element builds a `LineStyles` by struct literal), and `CellShaped`
  needed `pub(crate)` fields for the same reason — a child module sees its
  parent's privates, but the parent does not see a child's. `workspace/testhooks.rs`
  needed nothing at all: as a child of `workspace` it reads the window's private
  fields exactly as before. `tests/popup/mod.rs` had to keep `place` and
  `bottom_note`, which look like pointer fixtures but the offer-list test asks for
  a panel near the bottom of the window too.
  **P2.1 (2026-11-01):** new `command.rs` 466, 84 of them its own tests, and
  `workspace/commands.rs` 168 **deleted** — the palette's table moved into the
  registry instead of the registry wrapping it. `ex.rs` 250 → 362 (the id and
  no-argument accessors plus their tests), `workspace/edits.rs` 486 → 507,
  `workspace/open.rs` 352 → 358, and `workspace/views.rs` lost the duplicate
  `flip_typewriter` (187).
  **P2.2 and `:q!` (the same day):** `command.rs` 466 → **606** (the docs renderer,
  102 of the file its own tests), `tests/commands.rs` 298 → 397 (the three quit
  tests), and `workspace/mod.rs` went back over the rule at 1020 on the way, so the
  four exit functions — `quit`, `quit_forced`, `write_quit`, `leave` — moved to
  `workspace/exit.rs` 62 → **151**, leaving `mod.rs` at **933**. Nothing new is near
  the rule; `editor/mod.rs` 991 still is.
  **P2.3 (2026-11-01):** new core `live.rs` **365** (the contract: lock, token,
  endpoints, status, client, probe — 130 of them its tests), new app `live/`
  `{mod,state}.rs` **383/161**, new `workspace/live.rs` **151**, new
  `tests/live.rs` **117**. `crates/mcp`'s one 294-line `main.rs` split into
  `{main,vault_tools,live,resources}.rs` **290/205/311/122** — the split was forced
  by the live half, not chosen for its own sake. `workspace/mod.rs` 933 → **953**
  (three fields and one call), `editor/mod.rs` **993**: it is at the rule's door, and
  the next thing that wants to live there is a split, not a method.
  **P2.4 (2026-11-01):** new core `glob.rs` **185** (99 of them its tests) and
  `config/profile.rs` **197** (110 tests) — the pattern vocabulary and the scope
  model, both in core so the app can enforce the same rules later. `config/mod.rs`
  503 → **557**, and `crates/mcp` grew inside its existing files:
  `main.rs` 290 → **506**, `vault_tools.rs` 205 → **385**, `live.rs` 311 → **377**,
  `resources.rs` 122 → **206**. Nothing new is over the rule.
  **P2.5a (2026-11-01):** new core `diff.rs` **624** (351 of them its tests — the
  biggest new file, and the diff primitive P4.2 reuses) and `pending.rs` **451**
  (127 tests); new `crates/mcp/src/pending_tools.rs` **373** (155 tests); new app
  `review.rs` **383** (the strip widget), `workspace/review.rs` **520** (the window's
  half) and `tests/review.rs` **506**. Grown inside existing files: `command.rs` 601 →
  **671** (7 registry rows), `workspace/mod.rs` 953 → **978** (three fields, the beat,
  and the close hook), `ex.rs` 364 → **384**, `keys.rs` 238 → **262**, `vim/mod.rs`
  405 → **434**, `vim/motions.rs` 366 → **378**, `editor/render.rs` and `acts.rs` a
  few lines each. `editor/mod.rs` is unchanged at **993** — the review work went into
  new files rather than through its door.
  **P3.4 Task 5 (2026-11-02):** new `crates/app/src/graph/mod.rs` **162** and
  `tests/graph.rs` **446**. Grown inside existing files: `workspace/tabs.rs` 472 →
  **812** (the tab *kind* half — `TabContent`, the MRU seat, the graph doors),
  `workspace/testhooks.rs` 250 → **304**, `workspace/render.rs` 569 → **617**,
  `command.rs` 732 → **747** (the `graph.open` row), `ex.rs` 427 → **436**,
  `workspace/keys.rs` 267 → **279**, `workspace/session.rs` 206 → **234**, core
  `session.rs` 197 → **213**, `vim/mod.rs` 441 → **448**.
  `workspace/mod.rs` went over the rule at **1110** (the graph index field, the MRU
  seat, and the `Option` guards), so its checker half — the six methods that hand the
  note to the server and turn its answers into marks — moved to
  `workspace/checker.rs` **142**, leaving `mod.rs` at **989**: below where it started.
  **P3.4 Task 6 (2026-11-02):** new `graph/frame.rs` **55**, `graph/sim.rs` **234**,
  `graph/render.rs` **196**; `graph/mod.rs` 162 → **295** (the camera and the canvas
  element), `tests/graph.rs` 446 → **708**. Grown: `workspace/tabs.rs` 812 → **933**
  (the sim, the beat, and the settle door the tests drive), `testhooks.rs` 304 →
  **337**, `workspace/session.rs` 234 → **245**, `workspace/themes.rs` 176 → **194**,
  core `session.rs` 213 → **234**.
  `mod.rs` was back over the rule at **1003** — three fields is all it takes at that
  size — so the note open/save half (`open_note`, `load_note`, `open_note_at`,
  `follow_link`, `save`, `write_note`, `write_tab`, `queue_autosave`, `autosave`,
  `autosave_all`) moved to `workspace/notes.rs` **262**, leaving `mod.rs` at **760**
  with room for the graph's remaining tasks. `tabs.rs` at **933** is the next one to
  watch, and `editor/mod.rs` is still the other at **993**.
  **P3.4 Task 7 (2026-11-02):** `graph/mod.rs` 295 → **658** (the pointer, the keyboard
  and the camera they move), `graph/frame.rs` 55 → **133** (the grid and the hit tests),
  `graph/render.rs` 196 → **275**, `graph/sim.rs` 234 → **286**.
  `workspace/tabs.rs` was going over the rule again at 933 with the interaction doors
  landing on it, so the window's whole graph half (`graph_view`, `add_graph_tab`,
  `graph_summary`, `refresh_graph`, `pump_graph`, `graph_tick`, `settle_graph`,
  `graph_changes`, `graph_note_saved`, `graph_note_removed`, `open_graph`, `show_graph`,
  and the beat's constants) moved to `workspace/graph.rs` **345**, leaving `tabs.rs` at
  **658**. `tests/graph.rs` went over at **1142** and became `tests/graph/` — `mod.rs`
  **137** (the shared fixtures), `tab.rs` **349**, `canvas.rs` **241**, `interactions.rs`
  **429**. `workspace/testhooks.rs` is at **419** and `graph/mod.rs` at **658** are the
  two to watch next; `editor/mod.rs` is still **993**.
  **P3.4 Task 8 (2026-11-02):** the filter strip. `graph/mod.rs` 658 → **1046** with it,
  which is over the rule, so the strip became `graph/panel.rs` **383** (the context name,
  the chips, the strip's handlers, the `FieldOwner` and `EntityInputHandler` impls, and
  the field itself), leaving `mod.rs` at **698** with the state the strip draws from.
  `graph/sim.rs` 286 → **301** (`build` takes the visibility mask), `workspace/graph.rs`
  345 → **414** (`graph_visibility`, the filtered counts, `rebuild_graph` /
  `graph_set_filter`), `workspace/session.rs` 245 → **285** (the seat's two halves),
  `workspace/testhooks.rs` 419 → **443**, `workspace/keys.rs` 319 → **342**, `acts.rs`
  **255** (five actions), core `session.rs` 234 → **275** (`GraphFilterSeat`),
  `workspace/mod.rs` 760 → **767** (the filter field). `tests/graph/` grew `filter.rs`
  **307** and moved the disc-counting helpers up into `mod.rs` **178** (a helper in one
  child module is invisible to the others, and importing it by name would collide with the
  module of the same name), with `canvas.rs` down to **206**. `editor/mod.rs` is still
  **993**, and `graph/mod.rs` at **698** has room.
  **Big-vault fixes (2026-11-03):** the graph's hit-test grid is now bounded by the
  layout (`GRID_MAX_SPAN`, `graph/sim.rs` 317 → **347**) — see open thread 39 for the
  diverging simulation behind the 238 GB allocation; `graph/render.rs` 287 → **285**
  (labels ramp by *count*, never by opacity); `workspace/mod.rs` 767 → **771** (folders
  start closed), `workspace/tree.rs` 226 → **235** (`expand_ancestors`),
  `workspace/session.rs` 285 → **294** (the restored note is revealed). App **375** tests
  (three tree/picker tests re-keystroked for the new default, two added). Core could not
  be re-run: the graph track's in-flight `core/src/graph/sim.rs` does not compile
  (`min_deg` missing in the `Sim` initializer) as of this commit.
  **P3.4 polish + the jump chain (2026-11-02):** the graph tab's first run on a real
  window. The wheel direction, the label opacity, the header's size, the strip's
  keyboard, and a hit test that missed the nodes on the layout's edge — see open thread
  38. `graph/mod.rs` 698 → **747** (the frame counter's cell, `focus_target`, the header),
  new `graph/bench.rs` **90** (a temporary fps / paint-ms readout, its own module so it
  can be deleted in one file), `graph/frame.rs` 133 → **157** (the layout's bounds, and
  the hit test that uses them), `graph/sim.rs` 301 → **317**, `graph/render.rs` 275 →
  **287**, `graph/panel.rs` 383 → **394**. The jump chain became note-or-graph:
  `workspace/jumps.rs` 229 → **300** (`seat_jump`, and `Jump::path` is optional),
  core `session.rs` 275 → **281** (same for the file's `Jump`), `tests/graph/interactions.rs`
  429 → **533** (three new tests: every node is hit where it is drawn, the graph is a
  stop on the chain, and the session keeps that stop). App **371** tests, core **439**,
  mcp **35**; clippy unchanged from its baseline.

System dependency (Linux): `libxkbcommon-x11-devel` (plus fontconfig, freetype,
x11, xcb, wayland dev packages) and a working Vulkan driver (the Linux renderer
is wgpu).

Next steps, roughly in order:

1. ~~Wiki-link rendering/highlighting + navigation~~ Done: resolved links tinted,
   unresolved dimmed; `gd` (or the older `gx`) / ctrl+click follow the link under the
   cursor, and `gD` creates the missing note — beside the one in hand, or verbatim when
   the target spells a path — and follows it.
   Still TODO here: link preview, and jumping to a `#heading` anchor.
2. ~~Soft wrap~~ Done (see Open threads). Follow-ups there: screen-line `$`/`0`,
   display columns for tabs/multi-byte text.
3. ~~Resolve the ctrl+z / redo keystroke question~~ Done (keymap `+` → `-`).
   Re-test ctrl-z / ctrl-r / ctrl-y and `ctrl-s` in a live window. The
   `ctrl-shift-*` bindings are listed in the command palette now, so a dead one is
   worth a live check with `RUST_LOG=shale=trace` (the old trace lines that looked
   like proof of a swallowed chord predate the `ctrl-z` fix).
4. ~~Visual mode~~ and ~~`.` repeat~~ done (see Open threads). Next: the table
   goal, then live preview.
5. ~~Table-aware motions and manipulation (the table goal)~~ Done: the model, the
   row/column edits, the cell-aware motions, the keymap and the grid widget, plus
   the user's polish round (cell-to-cell `h`/`l`/`w`/`b`/`e`, `J`/`K` escaping
   the table while plain `j`/`k` can stop on the rule row, one undo step per
   table edit, `alt+hjkl` row/column moves) — see Open threads. Follow-ups:
   horizontal scrolling for a table wider than the window, and wide-glyph column
   widths.
6. ~~Live preview mode~~ stage 1 (markdown syntax styling, heading sizes and
   code-block backgrounds), stage 2a (hiding the markers of a row the cursor is
   not on, including inside table cells) and stage 2b (callouts, collapsing a
   code block's fence lines and a table's delimiter row out of the display model,
   and whole-row image embeds) are done — see Open threads. What is left here:
   images embedded inside a paragraph, horizontal scrolling for a table wider
   than the window, wide-glyph column widths, and the shaped-geometry display
   columns that would also settle j/k accuracy.
7. ~~Folding (header sections)~~ Done — see Open threads. `shale_core::fold` holds
   the regions and the closed-fold set, `Buffer::fold_view` turns them into the
   rows the display model drops, and `za`/`zc`/`zo`/`zd`/`zM`/`zR` plus a click on
   the marker drive it. Follow-ups: fold fenced blocks, callouts and tables too;
   keep fold state per note across sessions; `zz`/`zt`/`zb` scroll commands.
8. ~~Theming (light/dark, TOML theme files)~~ Done — see Open threads. The
   palette is `shale_core::theme::Palette`, `appearance.theme` selects it, and
   `appearance.font_size` is wired through the editor. ~~Switching themes without
   a restart~~ Done (2026-10-28): the palette's *Change the theme* and `:theme`
   both switch live, and the picker previews the palette its highlighted row
   names. ~~writing the chosen theme back to `shale.toml`~~ Done (2026-10-28, see
   the config bullet): a chosen theme is spliced into
   `<vault>/.shale/config.toml` the moment it is chosen. Follow-ups:
   painting the `code_*` roles from tree-sitter — the roles exist and `code_text`
   is used; the token roles are waiting for the parser.
9. ~~Editor bindings round: list / task / quote continuation on Enter~~ Done —
   see the continuation bullet in Open threads. `shale_core::continuation` decides
   what Enter does, the insert-mode handler applies it so the marker joins the
   undo group and `.`. Follow-ups: replaying a marker *removal* with `.`, deeper
   nesting of lists, and continuing a callout's body.
10. ~~HarperLS / LSP integration for spellcheck and grammar~~ Done for the note —
    see the spellcheck and popup bullets in Open threads. `crates/app/src/lsp` is
    the client, `[spellcheck]` in `shale.toml` names the server, what it finds is
    drawn as wavy underlines and counted in the status bar, and its `codeAction`s
    and its complaint reach the user through the popup (`K`, or the pointer on a
    marked word), and `:harper on|off|1|0` starts and stops the server without a
    restart. The handshake ordering is now the client's problem to get right —
    a note opened before `initialize` is answered is staged, not thrown away (see
    the live-feedback bullet). Left here: asking a server that advertises
    `hoverProvider` (Harper does not implement hover), and
    "support for custom language servers" is only half true — the config takes any
    command, but diagnostics and code actions are all Shale consumes. A popup that
    can list more rows than fit (Harper's seven just fit) and a grammar fix applied
    live are untested; `HarperRecordLint` writing Harper's own stats file is the
    first time a row touches anything outside the vault.
11. ~~Image display in vaults (gpui image elements)~~ mostly done: a row that is
    nothing but an embed is drawn as the picture (stage 2b). What is left is an
    image embedded *inside* a paragraph, and an `|alias` suffix on an embed is
    currently read as "no size".
12. ~~File tree: new/rename/delete, file watching~~ and ~~rewriting the wiki-links
    that point at a renamed note~~ Done (see Open threads). `enter`/`space` on a
    note row now opens it *and* moves the keyboard to the note (a folder row keeps
    the sidebar's keyboard). Left here: following an
    open note when something else renames it, rewriting links on a *folder*
    rename, and markdown links (`[text](Target.md)`) as well as wiki-links.
13. **Database tables (Obsidian bases)** — the user's goal, see the Database
    section above. Nothing built yet, but the shape of it is already useful:
    a query result is a table that is *not* buffer text, and the grid paint
    (`table_view::plans_by_row` + `LineElement`) is the widget it needs. Keep
    that geometry independent of `shale_core::table`'s buffer offsets so a
    rendered-from-a-query grid can reuse it, and keep the note files the source
    of truth (the DB in `<vault>/.shale` is a cache, updated incrementally in the
    background at startup and then on edits). `Vault::signature` is the
    incremental pass the user asked for: it stamps every path with size and mtime
    without reading a note, and `watch::VaultChanges::between` says which notes to
    re-index. Open/edit counts (the user's addition) are a separate counter table,
    written on open and debounced on edit, not something the signature can tell.
14. ~~Pickers, reused~~ Quick-open (`space f`, `g f`, `:e`), the **command
    palette** (`ctrl-shift-p`) and **vault search** (`ctrl-shift-f`, `space s`) are
    all done — see Open threads. `:` is its own thing now (vim's command line,
    matched exactly), which is what keeps a one-letter command out of the fuzzy
    list. What is left there is polish: ~~clickable rows~~ done (the pointer picks
    the row it is over, and a click is `enter`; the arrows move the highlighted row
    and every letter types into the query), a scrolling
    list once a vault outgrows the 12-row window, search options in the UI, a
    prefix that switches what the picker searches, and jumping to the matched
    column rather than the start of the line.
15. ~~Config and vault metadata in `<vault>/.shale/`~~ and ~~persisting a live
    theme switch~~ Done (2026-10-28). Shale has **one** config location:
    `<vault>/.shale/config.toml`. `crates/core/src/config/` is the whole subject —
    `mod.rs` the settings, the path (`Config::path`), `Config::load` (read-only)
    and `Config::load_or_create` (what `main` calls: it writes
    `Config::starter()` for a vault that has no config, and **moves** a vault's
    old root-level `shale.toml` into `.shale` rather than reading from two places,
    reporting which happened as a `ConfigSource`); `edit.rs` the writer.
    **The writer is a splice, not a rewrite.** The config file is the user's: it
    carries the comments that explain every key, and hand edits must survive. So
    `edit::set` finds the line that sets the key, replaces only its value, and
    keeps the indentation and the comment written beside it; a key the file never
    mentioned is added inside its table, and a table that isn't there is appended.
    A commented-out `# theme = "x"` is not a setting and stays a comment. CRLF
    files stay CRLF. Writes are atomic — `edit::set` now goes through
    `atomic::write_file`, the shared temp+rename writer P1.5 made the rule for
    every file Shale owns. Because the writer
    can add what is missing, the file can stay **incremental**: the starter holds
    the core settings at their defaults, and a setting added later need not appear
    until it changes.
    **A chosen theme is saved the moment it is chosen** — the picker's `enter` and
    `:theme <name>` both call `Workspace::persist_theme`, which rewrites
    `appearance.theme` and replaces the `Rc<Config>` the window holds so the
    session agrees with the file. A *preview* never writes, and `escape` still just
    puts the old palette back. A write that fails is reported on the status line
    (`theme: nord, not saved: …`) and survived: the theme is already on screen.
    **Git:** `examples/demo-vault/.shale/config.toml` is committed once as the
    template — generated straight out of `Config::starter()`, so template and
    generated file cannot drift — then untracked, with `.shale/` in `.gitignore`
    so config churn and the future `shale.db` never dirty the tree. The file tree
    already refuses to show or touch a dot directory (`Vault::IGNORED_DIRS`,
    `guard_unprotected`), so `.shale` is invisible to the vault by construction.
    - **Deferred from this thread (2026-10-29, when the user chose to pivot)**: the
      note's **view** is not a setting. `[appearance] live_preview` is still parsed
      and defaulted, but **nothing in the app reads it any more** — the three views
      (thread 19) replaced it, and `:live` / `:raw` / `:preview` are per-session
      today. The plan is `[editor] view = "live" | "raw" | "preview"`, written when
      the user changes it exactly as the theme is, so a vault the user is reading
      rather than writing stays read across a restart. **The wrinkle**: `Config`
      denies unknown fields, so shipping it means the loader has to *migrate* a file
      that still says `live_preview` (or the splice rewrites that line) rather than
      turn the user's own config into a parse error — the failure mode the
      `autosave`-key story in this section is a reminder of.
      **Other things still hardcoded** now that the writer exists: the two row
      counts (`picker::VISIBLE_ROWS` 12, `popup::VISIBLE_ROWS` 8), the note's
      padding (`px_4`/`pt_3`/`pb_2` in `workspace/render.rs`), and the grace period
      P1.5 wants before a quit. Each is one field and one `edit::set` away.
      **Where the view setting belongs:** roadmap **P1.8, session state** — the
      vault's open note, cursor and scroll, the file tree's expanded folders, the
      view, the jump chain, and later the tabs and panes, in `.shale/session.json`
      rather than the DB (the DB is a rebuildable cache; this is state the user
      chose). The view is the first piece of that to land.

16. **`/` search in the open note** — Done (2026-10-28, P0.5). Decided: the open
    buffer, not the vault, which stays `ctrl-shift-f`'s job.
    - **The matcher** is `shale_core::search::find_all`: literal rather than fuzzy
      (a query that matched by subsequence would move the cursor somewhere the query
      is not), **smart case** (an all-lowercase query folds, a query with a capital
      in it is exact — vim's `/`), **non-overlapping** (`aa` in `aaaa` is two hits,
      which is what stepping with `n` needs), and it walks characters instead of a
      case-folded copy so the ranges stay byte offsets into the note (`İ` folds to
      two characters). A fold that changes length (`ß`) is not chased.
    - **Who owns what.** `workspace/search.rs` holds `SearchState { query, hits,
      index }` and every handler; `MarkdownEditor` only draws (`set_hits`,
      `hits_in`, and `reveal_offset` for the jump). That split is what lets the query
      outlive the field, so `n`/`N` work after `enter` closed it. `PromptKind::Search`
      reuses the one-line field, and the new `PromptEvent::Changed` — emitted from
      every path that edits the field's text — is what makes the search answer while
      the query is still being typed.
    - **Keys**: `/`, `n` and `N` in `vim-normal` only, and they must stay unbound in
      the `prompt` and `picker` contexts, which are text fields where a query may
      hold any letter. `n` names a new note only in the `tree` context; the global
      new-note key is `ctrl-n`.
    - **Drift**: the matches are byte offsets, so `EditorEvent::Changed` re-runs the
      query (`refresh_search`) rather than let a highlight slide onto whatever moved
      into its place; opening another note, or deleting the open one, ends the search.
      A click in the note closes the field but **keeps** the matches — the click was
      the cursor moving, not the query being abandoned.
    - **Colours**: no new palette roles. Every match is `highlight_bg` (the
      `==highlight==` role) and the current one `selection`, both painted as run
      backgrounds in `line.rs::build_runs`, over the markdown styling and the
      checker's squiggle. A dedicated `search_*` pair is the follow-up if a theme
      ever wants them apart from those.
    - **Left out**: `*`/`#` (search the word under the cursor), `\c`/`\C` case
      overrides, regex, and showing the count beside the field rather than in the
      status bar (`3/17`, or `no match for x`).

17. **`ctrl-backspace` — delete the word before the caret** — Done (2026-10-29),
    in every surface that edits text: insert mode in the note, and the one-line
    field in the prompt and the pickers.
    - **One definition of "word".** `shale_core::buffer::word_back(text, at)` is a
      free function over `&str`, and `Buffer::word_backward` (vim's `b`) is now a
      two-line call to it. That is deliberate: the fields hold a `SharedString`
      rather than a `Buffer`, and a word that meant one thing in a note and another
      in a query would be a bug nobody could see. The existing word-motion tests are
      what prove the extraction was faithful — they pass unchanged.
    - **The rule is vim's `i_CTRL-W`**: the blanks between the cursor and the word
      go with the word, so deleting after typing a space takes the word too. Word
      classes are vim's (keyword runs, punctuation runs, whitespace), so
      `ctrl-backspace` on `inbox/My` takes `My`, then `/`.
    - **Why not `ctrl-w`**, which is vim's own key for this: `ctrl-w h`/`ctrl-w l`
      are the focus chords, and binding `ctrl-w` in insert mode would shadow them
      there. `ctrl-backspace` is what every other Linux editor uses and costs
      nothing.
    - **Keystroke shape** (the part a test has to pin): the Linux platform reports
      the BackSpace keysym as the key named `backspace` with control set and **no**
      `key_char`, so `ctrl-backspace` is bindable directly and no text arrives
      through the input handler on the same press.
    - **Undo**: the delete is an ordinary buffer edit, so in insert mode it joins the
      session's undo group — one `u` brings back the typed text and the deletes
      together.

18. **The jump chain — `ctrl-o` back, `ctrl-i` forward** — Done (2026-10-29,
    P0.5b), the Goals promise, and the reason quick-open moved off `ctrl-o`.
    - **Browser-shaped state** in `workspace/jumps.rs`: `Jumps { back, forward }`
      with `LIMIT` 100, vim's jumplist size. `ctrl-i` means "undo my `ctrl-o`"
      rather than "the next note I happened to visit" because the place being left
      is pushed onto the other half by the same `step` call, and choosing somewhere
      new clears `forward`.
    - **A jump is leaving one note for another**: a wiki-link, a quick-open or vault
      search row, a tree open, `:e`. The position remembered is the cursor's **byte
      offset**, restored with `editor.reveal_offset`, so coming back lands on the
      line the user was reading. `open_note` records and `load_note` reads; the split
      exists because the disk-reload path calls in for the note that is already on
      screen, and re-opening the open note is **not** a jump.
    - **`ctrl-o`/`ctrl-i` are context-free bindings**, so their handlers stand down
      while a prompt, picker or popup owns the keyboard (`overlay_owns_keys`, now
      also what `window_left`/`window_right` ask). Proved load-bearing: with the
      guard off, `ctrl-o` over an open picker changes the note underneath it.
    - **Quick-open gained `g f`** (a `Pending::Goto` chord next to `gx`) so it has
      three ways in — `space f`, `g f`, `:e` — and none of them cost a key the
      Goals asked for.
    - **Bookkeeping**: `forget(path)` on delete (and on every path the watcher
      reports removed), `rename(from, to)` on rename, so the chain cannot walk the
      user into a note that no longer exists or one that moved. `step` takes
      `Option<Jump>` for the place being left, which is `None` right after the open
      note is deleted — the moment `ctrl-o` is most wanted, with nothing on screen.
    - **Left for later**: jumps *within* one note (`gg`, `G`, a long `/` hop) are
      the next unit — same chain, different unit, and the note would not have to be
      re-read at all; `/` search is still missing from the command palette; and a
      rename done **outside** Shale, seen by the watcher as remove+add, leaves a dead
      entry the user has to step over (the read error lands on the status line).

19. **The note's three views — `:raw`, `:live`, `:preview`** — Done (2026-10-29,
    P0.6 plus the preview draft the user asked for alongside it).
    - **One switch, not two.** `crate::editor::View` is `Raw | Live | Preview`.
      Raw and preview are the same question answered at opposite ends — how much of
      the markdown should the frame show — so two independent flags would have had
      to define the nonsense combination (`raw` *and* `preview`) out anyway.
    - **The scan still runs.** Raw mode refuses to *show* the spans, not to compute
      them: folding, and whether a row is inside a fenced block (`enter` continuing
      a list marker inside code), are answers about the text rather than about the
      paint, and emptying the span cache would have quietly broken them.
    - **What raw turns off, where**: no style spans and no link spans reach the line
      element, no table plans (so no grid, no hidden `|`, no collapsed delimiter row,
      and table rows soft-wrap again), no image plans, no hidden markers, no heading
      sizes / code-block backgrounds / rules / callout boxes (all of which come from
      `row_styles`), and no collapsed fence lines. `gx` and ctrl-click still follow a
      link, because those ask the buffer.
    - **What preview turns on**: markers hidden on *every* row, the cursor's own
      included — the whole difference from live preview — and a read-only buffer.
    - **Read-only is a buffer flag** (`Buffer::set_read_only`), guarded at the top of
      every text mutator in `buffer/edits.rs`. That is the only place it can go:
      the vim engine, the table splices, paste and gpui's IME input handler each
      reach the text their own way. `undo`/`redo` are on the list because undoing is
      an edit; `set_text` is not, because loading a note is the window opening a
      file. Insert mode is refused outright in a read-only buffer rather than letting
      the user type into a note that silently swallows it, and `undo`/`redo`/paste
      now mark the note dirty only when the text really changed — otherwise the
      autosave is asked to write a note nobody touched.
    - **A view change ends an insert session** and drops the style and wrap caches:
      both hold what the *previous* view decided, and an open undo group over a
      buffer that has just stopped taking edits marks the note dirty for nothing.
    - **Ways in**: `:raw` (`source`, `src`), `:live`, `:preview` (`view`), and three
      palette rows. The status bar badges the view — `raw` / `preview` — in the
      accent colour whenever it is not live, and **that badge is the only report**:
      the view commands used to answer with a status message naming the same thing,
      which printed `preview` twice. It matters most for preview, where the note
      looks the same and simply refuses to type.
    - **The checker is off in preview** (2026-10-29, the user's rule). A note being
      read is a note not being written, and a wavy line over a word the user is
      reading is noise. It is done at the paint, not at the answer: `drawn_marks`
      returns nothing while the view is preview, so the *marks* the server sent are
      kept and come back on `:live` without a round trip. The panel is closed on the
      way in and refused on both ways in (`K` and the pointer), and the status bar's
      count is hidden with the badge rather than reporting zero for a check that is
      not shown. A panel that was already open does not outlive the view: it holds
      keyboard focus, and a panel for a note that no longer shows its errors is a
      panel the user cannot explain.
    - **The view is *not* in the config yet**: `[appearance] live_preview` is still
      parsed but no longer read by anything, and the view is per-session. Thread 15
      carries the plan (`[editor] view`) and the migration wrinkle, and roadmap
      P1.8 (session state) is where remembering it properly belongs.
    - **Keys**: `space r` raw, `space l` live, `space p` preview — the leader's
      chords, in the vim engine (`Vim::after_space`) rather than the keymap, so a
      lone `space` is still vim's right motion and never feels dead. They dispatch
      the same actions the palette and the command line dispatch, which is what
      makes `space p` close a checker's panel and move the badge instead of being a
      second way to set a flag. `space l` is the one that matters: a note in
      preview refuses typing, so the way out cannot need the command line.
      **The rule this exposed** — every key a leader chord uses must be bound in
      the keymap in its own right, or the keystroke never reaches the engine: `f`,
      `l`, `p` and `s` already were, `r` had to be bound (`VimR`) even though vim's
      replace-the-character is not implemented here.
    - **The badge names all three views** (2026-10-29, at the user's request), so
      the slot does not appear and disappear between them. Live is drawn in the
      chrome's quiet colour (`ui_dim`) and the two that change what the note will
      do in the accent.
    - **Left**: preview still draws a cursor rather than none.

20. **Markdown text objects — `diL`, `di#`, `ci*`, `` di` ``, `dit`** — Done
    (2026-10-29, P0.7).
    - **The vocabulary.** After `i` or `a`: `L` a wiki-link, embed or `[text](url)`,
      `#` the section a heading opens, `*` a callout box, backtick a fenced block
      (or an inline code span when the cursor is not inside one), `t` a table cell.
      `w` and `p` are unchanged. Lowercase `l` stays the right motion, which is why
      the link is capital `L`.
    - **One parser, not two.** `mdstyle::object` answers every range from the
      [`crate::mdstyle::style_spans`] scan live preview already runs: a callout is a
      run of contiguous `Style::Callout` spans, a code block is a pair of
      `Style::CodeFence` spans, a section is the `Style::Heading` / `Style::HeadingMarker`
      spans between one heading and the next of the same or a higher level. Writing a
      second markdown parser is how the two drift apart, and the scan's fence
      awareness comes free — a `#` in a code block cannot open a section, and a link
      inside a code span is not a link. Links are the one object that needs a
      construct's *extent* rather than its styled ranges, so they reuse the inline
      scanner's own `wiki_link` / `md_link` (now `pub(super)`) to measure.
    - **The table cell is answered where the tables already are.** `object_range`
      gained a `located: Option<Located>` parameter, so `it` / `at` read the cell the
      caller parsed for its cell motions rather than re-finding it: `it` is
      `(cell.start, cell.end)` (padding out), `at` runs to the closing pipe so the
      column collapses instead of leaving an empty cell. `crates/core/src/table.rs`
      needed nothing new.
    - **No keymap entries were needed** — the discovery worth remembering. A text
      object's scope letter is a *literal argument*, and gpui routes unbound
      printable characters through the IME input handler, where
      `MarkdownEditor::replace_text_in_range` already forwards them to
      `self.normal(Key::Char(c))` whenever `vim.waiting_for_literal()`. That is how
      `#`, `*` and the backtick reach the engine. Contrast the `space r` **chord**
      (thread 19), whose second key is not an argument and so needed a `VimR`
      binding.
    - **Read-only and the order of two guards.** `apply_range` now refuses every
      operator but yank when the buffer is read-only, which is what keeps `d` from
      filling the register with text it never deleted and `c` from entering an insert
      mode the view will not give. Yank is allowed on purpose: a note being read is a
      note whose text the user may well want to copy. In `editor/input.rs` the
      literal forwarding had to move *above* the read-only check, because the scope
      letter is an argument and not an edit — otherwise `y i #` silently died in
      preview. Both guards were proven load-bearing by patching each off and watching
      a test fail.
    - **A missing object cancels the operator** (`Outcome::Stay`), like a find that
      matches nothing, rather than acting on a range nobody asked for.
    - **Counts stay a word/paragraph feature.** `d2aw` still sweeps two words; a
      count before a markdown object or a cell is ignored, because those are single
      constructs and `d2a#` has no meaning that isn't a guess.
    - **Inner vs outer**: `i#` leaves the heading's own line (so `ci#` retypes a
      section without losing its title), `a#` takes it; `i*` keeps the `>` markers so
      `ci*` retypes in place, `a*` removes the box; `i\`` is the code between the
      fences, `` a` `` the fences too; `iL` is the name, `aL` the brackets with it.
      An unclosed fence runs to the end of the note — the user is mid-edit.
    - **The one-line callout was the bug the user found** the same day. Its inner
      object was "everything after the header line", which for a box that *is* one
      line is nothing, so `ci*`, `di*` and `yi*` did nothing at all. With no body
      lines the title text is what the box says, so that is the inner object — and it
      stops at the header line's end, which is what keeps the `[!note]` marker (a
      separate, shorter span) from being deleted and turning the box into an ordinary
      quote. A box with no title text gets an empty range sitting where the text would
      go, so `ci*` puts the caret after the marker and lets the user write the box.
    - **Left**: nothing from that list — `diq` arrived later the same day
      (thread 22).

21. **The system clipboard, both ways** — Done (2026-10-29, alongside the objects).
    - **`space y`** (and `:yank` / `:clip` / `:copy`) puts what the user has to give
      on the *system* clipboard: the selection when there is one, because that is what
      they were looking at, and otherwise the last yank or delete. The status bar
      reports `copied 11 chars to the clipboard` or `nothing to copy`.
    - **`:paste`** (and `ctrl-shift-v`) is the way back in, and it now fills the vim
      register with what it reads, so `p`, `P` and `.` carry the same text on.
      Pasting from another program is how a register gets filled.
    - **Why the leader and not `y`:** vim's `y` is the engine's yank operator and
      stays inside the engine. The clipboard belongs to the window — `crates/core` has
      no clipboard to touch — so the engine answers `space y` with a request
      (`Outcome::YankClipboard`), exactly like `space f`, and the window does the I/O
      and owns the status line. `y` on its own still fills only the register, which a
      test asserts, because the two doors must not be confused.
    - **`Vim::register_text` / `Vim::set_register`** are the two new doors between the
      engine's unnamed register and the UI. Text that arrives with its own line break
      is linewise, so a whole-line copy from another program lands on a line of its
      own rather than in the middle of one.
    - **Mirrored the same day**, at the user's request (it is what Zed does): whatever
      the engine puts in its register is written to the system clipboard, so `y` and
      `d` are cuts other programs can see; and a `p` whose clipboard holds something
      Shale did not put there pastes *that* instead of the last yank. The clipboard is
      read only on a key that will really paste — `Vim::awaiting_chord` covers the
      `space` and `g` chords, a pending operator, a find and a text object — because
      reading it is a round trip to whichever program owns it. The editor's
      `clipboard_mirror` field holds the last text Shale wrote or read, which is what
      makes both halves cheap: a yank only writes when its text differs, a `p` only
      pulls when the clipboard differs.
    - **`c` is a cut too** (the user asked for it the same day): `cw` / `ciw` / `cc`
      put what they replace into the register, so `p` can put the old word or line
      back somewhere else and the mirror shows other programs the change. Visual mode
      already worked this way; only the normal-mode operator was missing it.
    - **The gap that mirroring exposed:** linewise `dd` never filled the register, so
      `p` after `dd` pasted whatever an older yank had left. A delete is a cut, and
      with the mirror it is a cut other programs can see, so `dd` now yanks the lines
      before removing them.
    - **Merged with `ctrl-shift-c` (2026-11-01, alongside the command registry).**
      The mirror made `space y` redundant as a way to get a yank *out* — `y`, `d` and
      `c` already reach the clipboard on their own — and what it really duplicated was
      `ctrl-shift-c`: the two computed the same selection range and copied it, under
      two ids, two actions and two handlers. There is one command now,
      **`clipboard.copy`**, reached by `ctrl-shift-c`, `space y` and
      `:y`/`:yank`/`:clip`/`:copy`, handled once by the window, and it always reports
      what went. `CopyText` is the action; the app's `YankClipboard` action is gone
      (the engine's `Outcome::YankClipboard` stays — it names what the chord asks
      for, not the command). What the command still does that a plain `y` cannot:
      take a **selection**, say out loud how much went, and push the register back out
      when another program has taken the clipboard since the last yank.
    - **Found while testing that merge, deliberately not fixed:** char-wise visual
      selection is inclusive of the head for *every* motion, so `vw` selects
      `first l` where vim selects `first ` — vim's `w` is an **exclusive** motion and
      this engine has no such category. `selection_range` is what the highlight, the
      visual `d`/`c`/`y` and the copy all read, so the extra character shows up in
      each of them. `vl`, `vll` and `ve` are right; the word motions are one char too
      wide.

22. **Smart quotes — the `q` object, and the rendering that follows** — both Done
    (2026-10-29). The object came first; the rendering is roadmap P0.7c.
    - **The files keep straight quotes** (the user's rule): they are what the
      keyboard types and what grep, git and every other tool expects to see. Only
      the rendering views turn them curly.
    - **`mdstyle::quotes` answers what each mark *means***: `Open`, `Close` or
      `Apostrophe`. A `"` opens unless a word character sits directly before it; a
      `'` between two word characters is an apostrophe and never a quotation
      (`don't`), and one at the end of a word (`rockin'`) is a closer. Code spans and
      fenced blocks are skipped entirely — a string delimiter in a program is left
      exactly as typed and does not flip the quotes around it — and the state resets
      at a blank line, so one unbalanced mark cannot turn the rest of the note inside
      out.
    - **One answer, two questions**: which glyph to draw, and what `diq` / `ciq` /
      `daq` selects. Nested quotations resolve to the innermost one under the cursor.
      `q` is not in the keymap, so it reaches the engine through the IME literal
      route, like `#`, `*` and the backtick (thread 20).
    - **The bug the user found** (same day): a quotation on the line *under* a list
      item, a callout or a fence had no pair at all, and in a list whose items are
      quoted every item after the first lost its opener. **Not a quirk of the section
      parser** — the quote scan only ever looked at the character before the mark and
      never treated a newline as one, so the previous line's last letter decided the
      reading. A line break now resets that state, which also keeps the rule local to
      the line instead of a state machine one unbalanced mark could carry through the
      note. A test asks every object from the line below another block (link,
      quotation, section, callout, code) and all of them answer, so the other objects
      were never broken.
    - **Why the rendering needed a change of its own.** The painted line is tied
      back to the buffer by `preview::PieceMap`, and every mapping in it was byte
      arithmetic: `painted_index = painted_start + (buffer_offset - piece_start)`.
      A curly glyph is one character but three UTF-8 bytes, so substituting one
      breaks that identity — the cursor, clicks, selection painting, `/` matches
      and soft-wrap breaks all ride on it. There is a postmortem in this file about
      getting this machinery wrong, so it went in as its own commit with the app's
      paint, motion, wrap and search tests as the net.
    - **The rule that keeps it tractable: a substituted character is always a piece
      of its own.** `Piece` carries `(buf, painted, glyph)`, and only a glyph piece
      can have a painted length different from its note range — every other piece
      still maps with one subtraction, and nothing maps from the middle of a run.
      `Piece::painted_at` and `Piece::offset_at` are the only two places that know
      the difference: an offset at the end of a substituted character lands *after*
      the glyph (the cursor sits beside the quote, not inside it), and any of the
      glyph's three painted bytes answers with the quote's own single byte (a click
      on a curly quote lands on the straight one in the file). `rebase_spans`,
      `rebase_marks` and `rebase_links` widen a range over a glyph for free, since
      they all go through `painted_at`.
    - **Three call sites, one source.** `refresh_quotes` runs `quotes::marks` over
      the frame's style spans once per buffer change into `quote_cache`, and
      returns nothing at all in raw mode — which is what keeps raw looking like the
      file. `row_paint(hidden)` bundles each row's visible pieces with its
      substitutions in one forward walk, because the wrap model has to measure
      exactly the string the frame paints: `RowPaint` is what `display_lines` takes
      now, and whether a row was rewritten is part of the wrap cache key. The three
      builders are `LineLayout::build(text, pieces, subs)` for an ordinary display
      line, the same map for a table cell in `line.rs`, and
      `PieceMap::offset_for_index` for a wrap break. `offset_for_visible_index` is
      gone; the map does that job.
    - **Tests**: 16 in `mdstyle/object.rs`, 11 in `vim/tests/objects.rs` (engine
      wiring, the read-only rule, preview refusing edits), 2 app tests for the
      end-to-end keystrokes, 1 that preview still answers keys that are not edits.
      The rendering adds 10 in `preview.rs` (the piece arithmetic, a substitution
      inside a hidden marker, a span widened over a glyph) and 7 in
      `tests/quotes.rs` (live and preview curly, raw straight, code left alone,
      typing keeps the note straight, a pointer on a curly glyph, a wrapped row
      curly all the way down, a table cell). Taking the substitutions out of the
      frame fails 5 of those 7, so the net is load-bearing.
    - **Found later (2026-10-30), on Windows:** `PieceMap::identity(start, end)` was
      setting the piece's **painted** range to `(start, end)` — buffer coordinates.
      It cancelled out everywhere it was used, because a painted index handed back to
      `Piece::offset_at` came from the same shaped line it had been measured on. It
      stopped cancelling out for a row painted as an **embedded image**: that row's
      shaped line is empty, so `closest_index_for_x` answers painted index 0, and
      `0 - painted.0` subtracted underflowed. Linux never took the path; Windows
      surfaced it on alt-tab and on mouse-over. The fix is `painted: (0, end - start)`
      — a piece is indexed from its own front — which also makes a click on a
      picture mean the start of its row rather than byte 0 of the note. `saturating_
      sub` in `painted_at`/`offset_at` is the belt-and-braces for the paint loop.
      `an_identity_map_starts_at_the_front_of_its_own_text` is the test that carries
      it: revert `identity` and only that test fails.

23. **Focus / typewriter mode — `space d`, `:focus`, `:typewriter`** — Done
    (2026-10-30, P0.8). Two ways the frame can follow the cursor instead of the
    other way round, and one piece of machinery both needed: `crates/app/src/dim.rs`.
    - **One question, one system.** `row_alphas(text, spans, cursor, scope,
      line_count)` answers "how far is this row from the caret?" and the renderer
      turns the answer into a colour. The roadmap wants search-illumination and
      note-pinning (P1/P2) to reuse the same ramp rather than grow a second one, so
      the module knows nothing about gpui: it returns `Vec<f32>`, one alpha per buffer
      row, and `theme::RunStyle::faded` and `dim::fade` are the only places a colour
      is touched.
    - **The block model, not a line count.** A block is a maximal run of non-blank
      rows; a heading row is a block of its own, and so is each blank row. That is
      what makes the fade follow the note's shape: in `first\nsecond\n\nthird`, the
      caret on `first` lights `first` and `second`, dims the blank line one step, the
      next paragraph two, and everything past that holds at the floor. Three steps
      (`RAMP = [1.0, 0.7, 0.45]`) down to `FLOOR = 0.3`: the rest of the note has to
      stay readable, which is the difference between quiet and gone.
    - **Scope is a setting, and it reuses the text-object parser.** `scope =
      "section"` asks `mdstyle::object::range(cursor, Object::Section, false)` for the
      heading section the caret sits under and lights all of it, falling back to the
      block when the caret is above the first heading. `sentence` is not implemented:
      `Scope::from_word("sentence")` quietly gives `block`, which is the one rough
      edge a user should hear about before P1.
    - **Faded after coalescing, never on the caret.** `build_runs` dims each run once
      the neighbours that shared a style have merged, so the cost is one colour per
      run rather than per byte — and dimming *before* the coalescing pass would
      compare dimmed values and split runs that should be one. The caret, selection
      and search-hit backgrounds are never faded: a dimmed caret is a caret the user
      cannot find, which is the opposite of what the mode is for. Raw mode draws no
      fade at all, the same rule that keeps its markdown syntax, tables and embeds.
    - **Typewriter scroll reads the previous frame.** `bounds_for_item(cursor)` is
      last frame's child geometry, which is one frame behind at worst and costs no
      measuring of its own; the arithmetic is gpui's own `scroll_to_item` plus half a
      viewport to bring the line to the middle instead of the top, clamped to
      `(-max_offset.y, 0]`. It only acts when the caret *moved*, which is what leaves
      a reader who scrolled by hand alone. gpui's `ensure_cursor_visible` still runs
      alongside it: `ScrollStrategy::FirstVisible` moves the viewport the minimum, so
      once the caret is centred it has nothing left to do — that turned out to be true
      and is why there is no special case for it in the editor.
    - **Reporting is split on purpose.** Focus mode shows a badge in the status bar
      (`focus block` / `focus section`) and `:focus` deliberately writes no status
      message, because the badge already says it; typewriter scroll has nothing on
      screen to show it, so `:typewriter` reports in the status line instead.
    - **Not config keys** (the user's ruling, 2026-10-30, the day after they
      shipped). They went into `[editor]` first, which was the wrong door: a config
      is what the user edits by hand before the window exists, and these are choices
      made *inside* a window — the same kind of thing as which note is open or which
      folders are expanded. They come out of `EditorConfig` and out of the starter
      snippet, and `focus_and_typewriter_are_not_config_keys` keeps them out (a
      a config that still names one is refused with `unknown field`, the same message
      a typo gets). Where they belong is roadmap **P1.8**, the `.shale/session.json`
      session file — which does not exist yet, so today both modes start off and
      nothing persists. That is a real gap, not a decision to leave them unsaved.
      Taking the config keys out also took away the only way to reach the `section`
      scope, which is how `:focus block|section` came to exist: a scope word sets the
      scope and leaves the mode where it was, since asking how wide the light is is
      not a request to turn it on. `:focus sentence` is accepted and answers `focus
      scope sentence is not built yet; using block` — the unbuilt scope admits it
      rather than reporting a scope it does not have.
    - **Tests**: 10 in `dim.rs` (the ramp and its floor, blocks and blank rows, the
      section scope, the fade arithmetic) and 11 in `tests/focus.rs` (resting state,
      the ramp away from the caret, raw never dims, `space d` both ways with the note
      untouched, `:focus on|off` and `:dim`, the section scope, the window starting
      with both modes off, and the typewriter pair). The typewriter pair is the
      interesting one: both tests jump with `5 0 G` and assert the caret's row is 49,
      then ask whether a line five rows *below* the caret is on screen. Centred, it
      is; pulled to the edge by gpui's minimal scroll, it is not. Asserting only "is
      the caret visible" passed in both cases and proved nothing — `scroll_to_item`
      already guarantees it.

24. **The status line stops reporting what the user already read** — Done
    (2026-10-30, found while testing P0.8).
    - **The complaint:** `:typewriter off` answered itself and then kept answering
      itself for the rest of the session, through every other change in the bar.
    - **The rule the bar follows now:** its segments are either *state* — the mode,
      the save dot, the checker's count, the search's readout, the focus badge — or
      a *message*. State is true for exactly as long as it is shown, so it clears
      itself by changing. A message is a reply to something that just happened, so
      it is parked with an 8 s countdown and cleared when it runs out.
    - **One way in:** all 37 places that had assigned `self.status` now call
      `Workspace::say`, which is the only place that arms the countdown. A new
      message replaces the parked `Task`, which drops the old countdown and restarts
      the wait; a sequence number is the belt to that brace, for a countdown that
      already woke up and has not applied yet. Same shape as the autosave debounce,
      on purpose.
    - **What the tests actually pin:** that a message is still there halfway through
      its wait and gone after it, that a second message gets its own full wait (leave
      the old countdown running instead of replacing it and all three fail), and that
      the mode and the save dot outlive the message. `Clock`, the simulated-clock
      helper, moved from `tests/autosave.rs` to `tests/mod.rs` — gpui's test executor
      needs two steps for a pause (advance the clock, then `run_until_parked`), and
      it has to be taken from the `TestAppContext` before a window borrows it.
    - **Watch out in tests:** the status countdown is 8 s and the autosave debounce
      is 2 s, so a test that advances one advances the other. The state-segment test
      runs with `autosave = false` for exactly that reason.
    - **Empty segments are not free (found 2026-10-31):** the message and the
      checker's count were unconditional children of a `gap_4` flex row, so when they
      were empty they still took a flex slot — a gap on each side of nothing, which is
      the wider space in the middle of the bar the user noticed. Every optional segment
      is now gated with `.when(!x.is_empty(), …)`.
    - **The word-count badge** (2026-10-31, P1.7's status-bar half): the open note's
      count at the right end of the bar, in `ui_dim` because it is a number to glance
      at rather than news. It counts the **buffer** (`MarkdownEditor::word_count`,
      borrowing it rather than copying, since the frame asks every frame), not the
      index — a count that lagged a save behind would be the stale state the bar is
      arranged to avoid. `word_badge(has_note, words)` is the free function render and
      the test hook both call, same shape as `save_indicator`. A probe confirmed the
      frame really does rebuild on an edit (3 → 6 renders across two keystrokes), so
      no extra `cx.notify()` was needed to keep the bar live.

25. **The vault index: SQLite spine, the indexer, and `:wordcount`** — Phase 1 up to
    P1.7 (2026-10-31). The notes stay the source of truth; the DB is a cache.
    - **Landed:** `crates/core/src/db/` (`Db` handle, single writer thread, WAL,
      schema v2, `index.rs` the indexer) wired into the window as
      `Workspace::db: Option<Arc<Db>>`, and `:wordcount [folder]` / `:wc` plus a
      palette row as the first feature that reads the index instead of the notes.
    - **Two schema columns the roadmap's sketch implied but did not name** (v2,
      unreleased, so v1 is dropped and rebuilt rather than migrated): `notes.size`,
      because `modified_at` is only as fine as a second and an edit inside that
      second is otherwise invisible to the startup pass — a test sets a note's mtime
      back to the stamped value, changes its length, and asserts the size is what
      noticed — and `links.target_kind` (`note`/`attachment`/`ghost`), which is what
      makes an unresolved-link list possible at all.
    - **The startup pass reuses the watcher's diff.** `Db::reconcile` turns the rows
      back into a `BTreeMap<PathBuf, Stamp>` and calls `VaultChanges::between`, so
      there is one "what changed on disk" in the project. It has to truncate the
      disk's mtimes to whole seconds first (`whole_seconds`): the index remembers
      seconds, a filesystem hands out nanoseconds, and without that every note looks
      modified at every startup.
    - **What counts as an event** (a decision, not an accident): create, delete,
      rename, and a modify whose provenance is *not* the user. A plain user save
      writes no row — autosave fires every two seconds of quiet, and what the user
      typed is git's history. The startup pass writes no events either: "new to the
      index" is not "created".
    - **Reading and parsing stay outside the write transaction**, on the caller's
      thread, so one unreadable note costs its own row and not the pass
      (`SyncReport.failed` names them). The writer thread never touches the disk.
    - **A missing index is a missing feature.** `index.enabled = false` or a DB that
      will not open leaves `db: None`; every index call from the window is
      best-effort and logs, so a failed index never fails the save that caused it,
      and `:wordcount` says there is no index rather than reporting zero. Same
      posture as a `harper-ls` that will not start.
    - **Not done yet:** frontmatter into
      `edges`, `events` line spans (they want the save diff), and MCP/template
      provenance, which wait on the features that write notes. (P1.5's signal
      half, P1.6's backups and P1.8's session file landed the same day — threads
      26, 27 and 28.)

26. **Shutdown integrity: the atomic write and the termination signal** — P1.5
    (2026-10-31).
    - **The roadmap's premise was wrong, and fixing that is most of the item:**
      "all writes atomic (temp + rename)" described a state that did not exist —
      `Vault::write` was a plain `fs::write`, which truncates the note before it
      writes it, so a crash or an ENOSPC mid-write could empty a note. The earlier
      claim that note writes were already atomic was false. `atomic.rs` is now the
      single write path for every file Shale owns (notes, the config splice, and
      later `session.json`): a dot-prefixed `.name.shale-tmp` in the same
      directory, `write_all`, `sync_all`, `rename`, cleanup on failure. The dot
      prefix is load-bearing and tested: a leftover from a hard kill is invisible
      to `list_markdown` and `signature` rather than becoming a note called
      `.a.md.shale-tmp`. No *directory* fsync — the one durability step whose cost
      is disproportionate; after a power cut the worst case is the rename not yet
      recorded, never a corrupt note.
    - **Two semantics `rename` changes silently, both restored:** it consults the
      *directory*, not the target, so a `chmod 444` note — a user saying *do not
      touch* — would be replaced over the lock; the write now refuses, and the
      refuse-to-close test only passes because of that check. And the replacement
      inode starts at the default mode, so editing a `0600` note would make it
      world-readable; the old mode is copied onto the staging file.
    - **The drain is a queued job, not a new mechanism:** `Db::flush()` queues a
      `wal_checkpoint(TRUNCATE)`, and the FIFO channel makes that job the barrier.
      The result — one DB file and no `-wal` — is what P1.6's backups will copy
      and what `PRAGMA integrity_check` inspects.
    - **Signals meet gpui through a flag:** a signal context allows nothing but an
      atomic store, so `main` installs SIGTERM/SIGHUP/SIGINT handlers
      (`signal-hook-registry`) that only raise an `AtomicBool`, and the window
      polls it every 200 ms (`workspace/exit.rs`). Seeing it means: write the
      dirty note, flush the index, `cx.quit()`. `quit`/`:q` gained the index flush
      too, and `save` is now a thin wrapper over `write_note` so every exit path
      shares one write; a failed save on an exit path is logged as well as said,
      because nobody is left to read the status bar.
    - **Tests:** four in `atomic.rs` (no leftovers, invisible crash leftover,
      read-only refusal, mode preserved), one in `db/tests.rs` (flush drains the
      queue and empties the `-wal`), two in `tests/exit.rs` (a raised flag writes
      the dirty note; no note open still exits cleanly). The live `kill -TERM` +
      `PRAGMA integrity_check` check on the demo vault is still owed by hand.

27. **The daily index backup** — P1.6 (2026-10-31).
    - **What a backup is for, given the DB is a cache:** insurance against a slow
      corruption being *read* into the graph, not against loss — the notes
      rebuild a deleted index in a second. One copy per day in
      `<vault>/.shale/backups/`, the newest seven kept; a few megabytes of cache,
      never a second vault.
    - **SQLite's online backup API, as a writer-thread job.** A plain file copy
      would race the checkpoint (the main DB file is rewritten piecemeal when the
      WAL folds in) and a torn copy is worse than none, because pruning would
      count it as one of seven. The writer thread is the one place the source
      cannot change mid-copy — the single tolerated exception to "no file I/O on
      the writer", bounded by the page-step size. The destination stages through
      the same dot-prefixed `.shale-tmp` convention as every other atomic write.
    - **Named by UTC day** (`shale-2026-10-31.db`), so the rotation does not move
      with the timezone and sorting the names sorts them chronologically — which
      is all `prune` needs. The epoch→civil-date conversion is `civil_from_days`
      (Hinnant's algorithm), tested at the year boundary and a leap day, because
      a date library is not wanted for one format string.
    - **The window's loop** (`workspace/index.rs`): first attempt at startup, so
      a vault opened on a new day is backed up without waiting; then hourly — a
      directory listing until the day rolls over, and `Db::backup()` answers
      `Ok(None)` when today's copy exists. Every outcome is a log line; a failed
      backup never disturbs the window. rusqlite's `backup` feature (the same
      bundled crate) is the only dependency change.

28. **The session file: what the vault looked like last time** — P1.8
    (2026-10-31).
    - **File, not DB, because it is chosen state, not derived state:** the index
      can be deleted and rebuilt from the notes; the session cannot be rebuilt
      from anything, so it lives in `.shale/session.json`, written with the same
      atomic discipline (thread 26) as every other file Shale owns. It is
      incremental like the config: every field `#[serde(default)]`, unknown
      fields ignored, so a newer Shale writes more and an older one reads less
      without either breaking. A file that does not parse is a log line and a
      fresh start — forgotten state is sad, a window that will not open is worse.
    - **What is in it:** the open note, its cursor (a **byte offset** — what the
      buffer takes directly, and a stale one simply clamps at restore) and scroll
      (gpui's own offset, saved and handed back as it came), the tree's expanded
      folders, the view, focus mode and its scope, typewriter scroll, and the
      jump chain. The last three of the frame decisions left the config on
      2026-10-30 for exactly this item. Tabs and panes will extend the same file
      when P3.1/P3.2 land.
    - **Two beats write it:** the autosave's pause (the moment the window knows
      what it looks like anyway) and every graceful exit — `:q`/`ctrl-q`, the
      window manager's close, and the termination signal. Restore is once, in
      `Workspace::new`, before the first frame: note first (through `load_note`,
      not `open_note` — restoring a seat is not a jump and must not shove the
      restored chain), then the frame's decisions, then the chain. A note
      deleted since last time opens nothing; the rest of the session still
      restores. The jump chain is capped both ways: the live chain at 100 per
      direction (`LIMIT`, vim's number) and `Jumps::restore` re-applies the cap
      on the way in, so a hand-edited or future-written session file cannot grow
      the window's chain past it.
    - **Scroll and cursor cooperate:** the saved offset is applied as saved, then
      gpui's `scroll_to_item` reveal pulls the cursor in with the *minimum*
      scroll — so the saved view stands when the cursor was already on screen,
      and the viewport moves only as far as it must when it was not.
    - **Every path in the file is `/`-joined text, on every platform (fixed
      2026-11-30).** The first writer took serde's `PathBuf` default, which is
      `Path::display` — `\` on Windows — and `.shale/` travels with the vault
      (Nextcloud, OneDrive, a copied folder), so a session written on one machine
      restored on the other as names holding backslashes: tabs, jumps and the
      recent list pointing at notes that do not exist, and `live_jumps` reporting
      those names to an agent that then could not open them. The writer now spells
      with `vault::rel_text`, the rule every other text path in the repo follows,
      and `session::portable_rel` reads both spellings back. The repair is
      loss-free because `checked_rel` refuses `\` in a note name on every platform
      — a backslash in this file can only be a separator some platform inserted.
    - **`workspace/mod.rs` crossed 1000 lines on the way in**, so the split the
      size notes had planned landed with it: `bar.rs` holds the bar's segments
      (`save_indicator`, `mode_label`, `word_badge`) and `STATUS_TTL`. Also
      noticed on the way: `mod testhooks` was ungated while every item in it was
      `#[cfg(test)]` — now the module itself is gated, which is what its header
      always claimed.
    - **Tests:** 4 in core `session.rs` (round trip, no file, partial file, and
      corrupt-is-an-error), 4 in `tests/session.rs` (the full restore including
      `ctrl-o` through the restart, the deleted-note case, the autosave beat, and
      `:q` leaving the session behind), and one in `jumps.rs` (a restored chain
      longer than the cap is trimmed at the far end of each half). The startup
      index pass now logs `indexed`/`removed`/`took_ms` at **info** when there
      was work and `took_ms` alone at **debug** when there was not — so the spine
      is visible on every launch, and the roadmap's rebuild-time check is a line
      to read after deleting `.shale/shale.db`.
29. **One command registry behind the palette and the `:` line** — P2.1
    (2026-11-01).
    - **`crates/app/src/command.rs` is the table, and `workspace/commands.rs` is
      gone.** A `Command` is seven fields: a stable dotted **id** (`note.save`,
      `theme.change`, `checker.on`), the palette **label**, the **keys** that reach
      it, the **ex** words that spell it (each a whole invocation, so `harper on`
      is one entry rather than `harper` plus an argument), how its **argument** is
      spelled, whether the palette lists it, and the gpui **action** that runs it.
      28 rows then (54 now, and `docs/commands.md` is the current list): 27 the palette
      listed, and `note.write-quit`, which is in the table so the docs and the parity
      test cover `:wq` but has no action and no row.
    - **The action is the handler, and that is what makes the two doors agree.**
      The keymap already named an action per command and the palette already
      dispatched it; the command line now dispatches the *same* action for every
      command that takes no argument — `answer_command` asks the parsed line for
      its `no_arg_command()` and dispatches it, after the line has closed and
      handed the keyboard back. So `:w`, `ctrl-s` and the palette's *Save the
      note* are one handler reached by one id. What stays in `ex` is only what an
      action cannot carry: an argument (`:theme gruvbox`, `:focus section`,
      `:wordcount notes/`, `:focus on`) — and those still resolve to a registry id
      through `command_id()`.
    - **Three tests hold the vocabularies together**, because a registry nobody
      checks is just a third copy with extra steps: every `ex` word in the table
      parses back to the id that lists it, every command `parse` knows has an id
      that is in the table, and every `Ex` variant carrying no argument is in
      `no_arg_command` — the last of the three is what keeps the `unreachable!`
      arm in `answer_command` unreachable.
    - **What the ids are for:** the docs generator (P2.2) and the MCP surface
      (P2.3) enumerate `Command::every()` instead of each keeping a list, and an
      agent names commands by id rather than by whatever the label happens to say
      this release. A command run from the command line is logged by id, which is
      the line to read when a key, a palette row and a word disagree.
    - **Two things this does not do.** The `keys` field is written by hand, not
      read out of the keymap, so rebinding a key means editing the row too: what
      `tests/keys.rs` proves is the behaviour, not the string. And
      `every()`/`ex()`/`args()` are `#[allow(dead_code)]` until P2.2 reads them —
      the running app only ever needs the palette's rows.
    - **`flip_typewriter` died on the way.** With a bare `:typewriter` dispatched
      as an action, `toggle_typewriter` became the only flip and the duplicate
      helper was deleted. `flip_focus` stays: `toggle_focus` is its only caller,
      and `:focus on|off` still needs `set_focus` directly.
    - **P2.2 the same day: the docs are generated from the table.**
      `Command::docs()` renders `docs/commands.md` — one row per command, id, label,
      keys, every command-line spelling with its argument, and a generated list of
      the commands the palette does not offer. The test `the_docs_are_the_registry`
      reads the file back and fails when it and the table disagree; the same test
      rewrites the file when `SHALE_UPDATE_DOCS=1` is in the environment, which is
      what you run after editing the table. **Why a file and not just a function:**
      roadmap P2.3 serves the reference as an MCP resource, and the standalone
      `shale-mcp` cannot link against the app binary — the generated text is the
      artifact both sides can see. `:help` is the same pipeline later.
    - **The palette does not search the `:` spellings,** which is what P2.2 found.
      Putting the command-line words in the palette's search text made `new note`
      match *Count the vault's words* (`n` in Cou**n**t, `e` in **e**, `w` in
      **w**ords, then `note` out of `[fold**e**r]`…). The hint still *shows* the
      first spelling, and the docs list all of them; the search is the label and the
      keys, as it was. A palette that offers the wrong command is worse than one
      that does not know an alias.
    - **`:q!`, and `:q` refusing a dirty note** (asked for while P2.2 was landing).
      Quitting still writes a dirty note on the way out **when autosave is on**: the
      disk is never more than a pause behind the screen, so writing is what the user
      meant. With `editor.autosave = false` they chose to save by hand, so `:q` (and
      `ctrl-q`, and the palette's *Quit Shale* — one command, one rule) refuses and
      the bar says `unsaved edits: :w to keep them, :q! to throw them away`. `:q!` is
      a new command (`app.quit-force`, `QuitForce`, no key bound, not in the palette:
      a list you pick from should not offer "throw the work away" next to *Quit
      Shale*) and exits without writing, logging that it discarded edits. `:wq` is
      now `write_quit`: write unconditionally, then exit only if the write worked —
      a failed write already said why in the bar, so the refusal message does not
      cover it up. The window manager's close button and a termination signal are
      unchanged: an exit the user did not type never refuses, and never discards.
30. **Two modes, one probe: the live MCP channel** — P2.3 (2026-11-01).
    - **The shape.** `shale-mcp` (stdio) answers for the vault itself; a running
      window answers for the window over loopback HTTP. The agent still talks to one
      server, and that server *proxies* the window: it reads
      `<vault>/.shale/mcp.lock` to find the port, then asks. `shale_core::live` is
      the contract both sides speak — the lock record, the token header, the four
      endpoint paths, the `Status` shape, the client and the probe — so neither side
      can invent field names the other will not read.
    - **The lockfile is a hint, never an authority.** That is the binding operational
      rule, and now the shape of the code: `probe()` asks the port and believes the
      answer. A `kill -9` leaves a lock naming a dead port, a port can be taken over,
      a token can be stale. Every question of the form "is the app there" goes
      through the probe, `shale://status` included.
    - **Loopback only, and a token.** The server binds `127.0.0.1:0` — port 0 because
      two vaults can be open at once — and every request must carry the token from
      the lock. That keeps other local processes from driving the window. It is not a
      secret from someone who can read `.shale/`, who could read the vault itself.
    - **Reads only, on purpose.** The four live tools report the open note, the
      cursor and selection, the jump chain and the status; nothing moves the user's
      screen. The operational rules forbid a tool that mutates without review, and
      the review path is P2.5 — so the module headers say what is deferred rather
      than leaving an agent to discover it.
    - **No note text in the live surface.** The window knows where the user is; the
      disk knows what the note says. An agent that wants the text uses `read_note`,
      and gets the same bytes the app reloads through the watcher.
    - **A snapshot, not the window.** gpui state belongs to the main thread, so the
      HTTP thread answers from a `Snapshot` the window publishes on a 250 ms beat:
      one struct copy four times a second, and a staleness shorter than anything an
      agent can act on. A copy per keystroke would be work paid for by nobody.
    - **`overlay` is present before the rule that needs it.** `/status` reports what
      has the keyboard (`none`/`picker`/`prompt`/`popup`) so that P2.5's queueing has
      something to read. Nothing acts on it yet.
    - **Resources, not only tools.** `shale://status` is the pollable open/close
      contract; `shale://commands` serves the P2.2 table (`--docs`, or found next to
      the repo — a missing table costs the resource, not the server). Stable context
      is a resource; a change is a tool.
    - **A graceful exit takes the port and the lock with it:** `leave()` and the
      window-manager hook both call `stop_live()`. A `kill -9` does not, which is
      precisely the case the probe exists for.
    - **Off is a real setting.** `[mcp] live = false` binds nothing at all; the
      window is unchanged and `shale-mcp` reports the vault half alone. A port that
      cannot be bound is the same posture as a spell server that will not start: a
      log line and a missing feature, never a failed launch.
    - **Not here yet:** the DB tools the roadmap's P2.3 line names (the standalone
      server still answers only for the files), the live *mutations* (P2.5), the
      tabs in the live surface (P3.1) and profiles (P2.4).
31. **Profiles: what one agent is allowed to touch** — P2.4 (2026-11-01).
    - **The shape.** `[mcp.profile."writing-help"]` in the vault's config, with
      `read`, `write`, `deny` (path patterns) and `tools` (an allowlist; empty is
      every tool). `shale-mcp --profile writing-help` picks one; no `--profile` is the
      whole vault, which is what this binary has always been, so nothing that worked
      yesterday stops working today.
    - **A typo fails closed.** `--profile writting-help` stops the server with a
      message listing the profiles the vault *does* define. A permission flag that
      quietly fell back to "no profile" would be a wider scope than the user typed,
      which is the one direction a permission system must not fail in.
    - **The pattern vocabulary is ours, and small** (`core/src/glob.rs`): a pattern
      with no wildcards is a **path prefix with a separator boundary** — `journal`
      covers `journal/2026/february.md` and not `journaling.md`, which is what someone
      means when they write `deny = ["journal"]` and what a substring matcher would
      have got wrong. `*` stays inside one path segment, `**` walks whole segments, a
      trailing `**` needs at least one (`notes/**` does not cover a note named
      `notes`), `?` is one character, matching is case-sensitive like the vault, and
      an empty pattern covers **nothing**. Nine tests, mostly about the boundaries.
    - **`deny` beats `read` and `write`,** and a denied path is not listed either.
      That is the binding rule, and it is a test (`deny_beats_read_and_write`).
    - **The leak this actually closes is listings, not reads.** `list_notes`,
      `search_notes` and `backlinks` all go through `McpProfile::visible` and the
      entries are filtered **before** the search runs — filtering the hits afterwards
      would still leak how many there were, and `max_hits` would be spent on notes the
      agent cannot see. `backlinks` is checked both ways: asking who links to a hidden
      note is refused, and a hidden note never appears in an answer about a visible
      one.
    - **`tools/list` is narrowed by the same allowlist as `tools/call`,** so a client
      is never shown a tool that will only refuse. `shale://status`'s `live_tools` is
      filtered the same way, because an agent that read two different answers from the
      same server would chase a tool that does not exist.
    - **The live surface can name a note the agent may not read** — the user is
      standing in it. So the answer loses the name: `path` becomes null with `hidden:
      true` beside it (withheld is a different fact from "there is no note"), and the
      jump chain drops what the scope cannot see. The cursor, view and mode still
      travel, because that is what the tools are for.
    - **A refusal is an answer, not a protocol failure:** `isError` plus a sentence
      that names who refused (`the profile "writing-help" may not write journal/…`) and,
      for a tool outside the allowlist, what *is* allowed. An agent that can read why
      stops retrying the same path.
    - **`shale://access`** reports the scope this connection runs in — the patterns,
      the tool list, and `tools_offered` (the offer, not just the rule). An agent's
      first question is what it may do; making it discover that by being refused is a
      worse contract than telling it.
    - **`review = true` refuses writes today.** The review path is P2.5, and until it
      exists a profile that promises review gets "not yet" rather than writes that
      skipped the promise. Fail closed, and say which roadmap item will open it.
    - **Write does not imply read.** A capture agent that may append to `inbox/` and
      never read it is a thing a user legitimately wants, so the two lists are
      independent rather than one implying the other.
    - **Still the vault's wall, not the profile's.** A path that escapes the vault is
      refused by `Vault::resolve` whatever the scope says; a profile narrows what is
      *inside*, it never moves the wall around it. That is why the enforcement lives in
      core (`config/profile.rs`) rather than in the MCP handlers: the app will need the
      same answers for presence and review.

32. **The queue and the strip: agent edit review, safety half** — P2.5a (2026-11-01).
    - **The MCP server writes the pending file itself.** `write_note` on a
      `review = true` profile diffs against the note on disk and calls
      `shale_core::pending::write`, returning the id in its tool result. That buys
      the two ruled behaviours for free: proposals arrive while Shale is closed, and
      they survive `kill -TERM` because they were never in the window's memory.
    - **Files are the source of truth, and no DB table was added.** The index may
      mirror the queue later; today `pending_edits` and the strip both answer from
      disk, so a corrupt or missing DB loses nothing. Said plainly rather than
      implied: the roadmap's "DB may index" half is deliberately unbuilt.
    - **One file per write call, TOML, `[[hunk]]` blocks carrying unified-diff
      text** — readable, git-diffable, openable in any editor, and it says what it
      wants to change without containing the note, which is what keeps it valid when
      the user edits in the meantime. The random hex tail is why two writes in the
      same second are two files.
    - **The watcher cannot see the queue, so the window polls it.** The vault watcher
      deliberately skips dot directories and `.shale` is not vault content — correct
      for the vault, wrong for the queue. Rather than exempt one dot directory from
      the watcher, the window reads the folder once a second. Cheap (a `read_dir` of
      a folder that is almost always empty), and under the latency of the agent's own
      tool call returning.
    - **Accept is apply-or-stale, run rather than asked.** `diff::apply` verifies the
      hunk's own context at its recorded line or says `Stale`; there is no
      re-anchoring by search and no 3-way merge. `diff::region` is the same verdict as
      a byte range, which is what lets an accept land in the open buffer as **one undo
      step** with the cursor and unsaved edits intact instead of rewriting the note.
      A note that is not open is written to disk and reported to the index.
    - **The queue file follows every decision.** `pending::without_hunk` drops the
      hunk and shifts the hunks below it by the exact line count the accepted one
      changed, so a two-hunk proposal does not go stale merely because something above
      it moved, and an accepted hunk is never offered twice. The file goes when its
      last hunk does.
    - **Two layers of keys, and the reason `]a`/`[a` are not a keymap chord.** Bare
      `j`/`k`/`y`/`x`/`o`/`za` live only in the strip's `review` context, so they never
      shadow yank and delete in prose; `]a`/`[a` are the only review keys in the note.
      Binding `"[ a"` in `vim-normal` **broke `f[`**: gpui holds a chord's first key as
      pending input, so the literal `[` never reached the editor's input handler. The
      keys are now single actions (`VimOpenBracket`/`VimCloseBracket`) and the vim
      engine owns the pair (`after_bracket`), the same way it owns `space`, `z`, `s`
      and `r`. `core/src/vim/tests/chords.rs` keeps the literal case pinned.
    - **Collapse is per proposal, keyed by id, and changes what `y` means**: one row
      for a whole proposal, and `y` accepts every hunk of it that still fits — "yes,
      do what you suggested" is one key rather than six.
    - **Quit posture mirrors the dirty note.** `:q` is refused once while proposals
      are unanswered and names `:review` and `:q!`; `:q!` leaves them queued for the
      next window; a window-manager close and a signal never refuse, because an exit
      the user did not type never argues with them. Nothing is ever lost either way —
      the files are on disk.
    - **Deferred on purpose:** the inline phantom-region overlay is P2.5b (strip
      authoritative, inline opportunistic); no in-place editing of a proposed hunk;
      accept is user-only, the agent keeps only `retract_pending`; no provenance badge
      saying which profile wrote what (P2.8).

33. **One editor per tab: what a tab is, and what it owes** — P3.1 (2026-11-02).
    - **The editor belongs to the tab.** The cheaper design — one editor whose text is
      swapped when the tab changes — is a third of the code and wrong: the cursor, the
      scroll, the folds, the view and the undo stack all live *in* the editor, so
      swapping text would let `u` in one tab undo another note's work. `Tab` owns an
      `Entity<MarkdownEditor>`, and `tests::tabs::a_tab_keeps_its_own_cursor_and_undo`
      is the test that says why. It is also what makes a per-tab view (this tab raw,
      that one preview) fall out for free instead of needing a second table of
      per-note state.
    - **The bar is never empty.** Closing the last tab *clears* it (no path, no text)
      rather than removing it — the same shape a window over an empty vault starts
      with. That invariant is what lets `Workspace::editor()` return an editor instead
      of an `Option`, and every part of the window (bar, checker, search, review,
      session, exits) leans on it. `tests::tabs::closing_the_last_tab_leaves_an_empty_one`
      pins it, and the empty tab is still a place to type.
    - **A tab's identity is a monotonic `id`, not its index.** The editor's
      subscription outlives the tab change that closing another tab causes, and an
      index shifts under it; `editor_event(id, …)` looks the tab up by id and drops
      the event if the tab is gone. Ids also make two tabs on one note legal — the
      "read the top of this note while I edit the bottom of it" case `ctrl-t` is for.
    - **Opening a note that is already open goes to its tab** (Obsidian's rule), and
    a note that is not open fills the tab in hand. Without the first half, following
    three links makes three tabs; without the second, `:e` becomes a tab factory.
    - **Autosave is per tab** (a `seq` and a `Task` inside `Tab`, the spawned task
      finding its tab by id), because a note typed in one tab must not cancel another
      tab's pending write — `a_tab_switch_does_not_cancel_another_tabs_write`. And an
      exit owes **every** tab: `:wq`, a quit with autosave on, a blur and a
      window-manager close write them all, while `:q` with autosave off is refused by
      a dirty note in a *background* tab, because "I save by hand" is a decision that
      belongs to that note too.
    - **The bug the design exposed: the keyboard belongs to the drawn editor.** With
      one editor per window, focus was a detail; with one per tab, the focused node is
      the *active tab's* editor, and after a tab change the focus tracker is still
      pointing at an entity that is no longer in the tree — every keystroke after the
      switch is silently lost, which is why `g T` appeared to do nothing. Fixed on two
      levels: the tab paths that have a window (`ctrl-t`, `g t`/`g T`, `:tabclose`,
      `:tabonly`, a click on a row or its `×`) move the keyboard immediately, and every
      path that does not (`:tabnext` from the command line, a session restore, a
      picker's choice) sets `focus_stale`, which the next frame pays — the same shape
      the hover subscription already needed, because a pointer can only hover over the
      note that is drawn. **Headless tests never draw a frame**, so a next-frame fix is
      invisible to them; that is why the immediate half is not just a latency saving.
    - **Second bug the tab tests caught: `session.view` overrode the restored tabs.**
      The shared tail of `restore_session` applied the pre-tab `view` field to the
      active tab *after* the loop had given each tab its own, so a note left in
      preview came back in live and took typing. `session.view` is now read only when
      the file has no `tabs` at all, which is also what keeps a pre-tab session file
      restoring exactly as it used to.
    - **`:tabonly` is not a save.** It writes the tabs it *closes* (a tab the user
      closed is not a wish to lose the note) and leaves the tab that stays dirty, dot
      lit. Vim agrees.
    - **Deferred on purpose:** a tab bar that scrolls when the tabs outgrow the width
      (they share it and ellipsize), `3gt` counting to a tab number, per-tab jump
      chains and per-tab checker answers (both are window-level today, and P3.2's
      panes ask the same question), drag-to-reorder, and middle-click-to-open-in-a-new-
      tab. `ctrl-w` stays reserved for the window commands P3.2 will want.

34. **A tab that is not a note: the graph tab, and what `Option` cost** — P3.4 Task 5
    (2026-11-02).
    - **`editor()` returning `Option` is the feature, not the fallout.** The old
      invariant ("there is always at least one tab, and it holds an editor") let every
      part of the window ask for the note and get one. A graph tab breaks that on
      purpose: the checker, `/`, the dirty dot, the word badge, the review strip and
      the view commands genuinely have nothing to act on, and an `Option` says so where
      a hidden empty editor would pretend otherwise. The refactor is mechanical but
      wide (about 80 `editor()` call sites), and each site had to *choose*: `note_editor()`
      for a command whose key did nothing is now a bar message (*no note open*),
      `if let Some` for a status segment that goes empty, `is_some_and` for a question
      about whether a note exists at all. `tests::graph::the_graph_tab_reports_no_note_state`
      pins the bar's shape, and `live_note` answering `view: "graph"` with an empty
      mode and a zero cursor is the MCP half of the same statement.
    - **The MRU note tab is what makes "open a note" work from the graph.** "Fill the
      current tab" cannot apply to a graph tab, and always adding a tab turns link
      navigation into a tab factory. So `Workspace::note_mru` holds a **tab id** (never
      an index — indexes shift under a close), updated on every frame change, and the
      order is: the tab that already holds the note → the MRU note tab → a new tab.
      `tree.rs`'s `focus_editor` uses the same field to answer `escape` from the graph:
      the keyboard goes to the note the user was last standing in.
    - **Closing the graph tab converts it in place.** `clear_tab` on a graph tab puts
      a fresh empty *note* tab under the same id rather than clearing a graph tab, and
      that is what closing the only tab does: the thing to fall back to is a place to
      write. `closing_the_only_graph_tab_leaves_a_place_to_write` is the test.
    - **Startup focus had to stop assuming the note.** `main.rs` and the tests'
      `open_window` both called `focus_editor` right after building the workspace. With
      the new "`focus_editor` leaves the graph for the note" rule, that threw a restored
      graph tab off screen at launch. Both now call `focus_active_tab`, which is the
      honest version: the keyboard goes where the frame is.
    - **The index is the window's, not the tab's.** `Workspace.graph` holds the one
      `GraphIndex`; it is built the first time a graph tab opens and then fed from the
      `VaultChanges` the window already computes, plus the saves and vault edits Shale
      makes itself. Two traps found on the way: `GraphIndex::set_note`/`remove_note`
      **rebuild the arena**, so a node index is only valid until the next change (Task
      6 must re-resolve every frame or keep its own stable id), and `graph_changes()`
      deliberately does not touch the panel — every caller has to follow it with
      `refresh_graph(cx)` or the counts row goes stale while the graph underneath is
      current.
    - **Headless gpui tests and a second focusable widget.** Three things cost time and
      are worth remembering: a `VisualTestContext` **does not repaint between
      keystrokes**, so a tab change made off the keystroke path leaves `focus_stale`
      set and the next keystroke is lost (drive those through `focus_active_tab` or the
      `show_tab_at` hook, not through a picker); `simulate_keystrokes("i typed")` does
      not insert text where `simulate_keystrokes("i")` + `simulate_input(" typed")`
      does; and vim's `space` motion moves the caret **right one character before the
      chord resolves**, so after `space g` a typing assertion has to match
      `contains(" typed")`, not `starts_with`.
    - **`space g` is resolved inside the vim engine**, not as a two-stroke keymap
      chord — the `]a`/`[a` lesson again: a chord holds its first key as pending input,
      and `g` is already the leader for `gx`/`gt`/`gT`. The engine answers
      `Outcome::OpenGraph`, and `keys.rs` binds only `escape` in the `graph` context.
    - **Deferred on purpose:** the canvas (Task 6), interactions and the keyboard
      context (Task 7), the filter panel (Task 8), the sim thread and the synchronous
      `advance(ticks)` (they arrive with positions to paint — a thread with nothing to
      ship is a thread with no purpose), camera and filter in `session.json` (nothing
      to store yet), the right-click menu (one popup slot, and the checker owns it),
      and DB-backed edge extraction. `Tab.path` becoming `Option` plus a `graph` flag
      is backwards compatible, so an old `session.json` still restores.

35. **A layout that survives its own rebuild: the graph's sim, camera and beat** —
    P3.4 Task 6 (2026-11-02).
    - **The sim belongs to the window; the view is a camera.** `Workspace.graph_sim`
      is the one `GraphSim` over the one `GraphIndex`, and `GraphView` holds no
      physics at all — it is handed a `GraphFrame` (an owned snapshot of positions,
      radii, kinds, labels and edges) whenever either moves. That is the integration
      contract's rule, and it is what lets M5j's minimap or a local-graph view look at
      *the same* positions instead of running a second simulation of one vault.
    - **A sim slot is identified by a string, not an index.** `GraphIndex::set_note`
      and `remove_note` **rebuild the arena**, and the rebuild iterates a `HashMap`,
      so both the node numbering and the slot order can change while the vault stays
      identical. Carrying positions by slot index would re-heat the whole layout on
      every save. So each slot carries its node's identity (`key`: the path for a
      note or attachment, `#label` / `?label` for a tag or ghost — the prefix is what
      keeps a tag `idea` from matching a ghost `idea`), and positions are carried
      across a rebuild **by that key**.
    - **"Did the graph change?" is a set question.** The answer compares sorted node
      identities and sorted endpoint-identity pairs (`canonical_links`), never
      ordered lists. Three outcomes, and the difference is what the user sees: no
      previous → full heat from the phyllotaxis spiral; **same shape** (a prose edit
      that changes no links) → positions, velocities *and* heat copied over, so the
      graph does not move at all; changed shape → survivors keep their positions and
      the sim re-heats to `REHEAT` 0.3, enough for the new node to find a place
      without the rest jumping. `an_edit_that_changes_no_links_leaves_the_layout_alone`
      and `a_new_link_carries_the_old_positions` are the two tests that hold this.
    - **The camera is *user-set or nothing*.** `GraphView.camera` is `Option` and
      `None` means "keep framing the whole graph", so every frame re-fits
      (`Camera::fit`, `FIT_MARGIN` 24 px) while the layout is still moving. Locking it
      to the first fit was a real bug, caught by a paint test: the fit is taken
      against the pre-settle spiral, so the settled graph ended up hanging off the
      edge of the screen. A user camera (session restore now; drag and wheel in Task
      7) ends the auto-fitting. The fit travels out through `pending_fit`, an
      `Rc<RefCell<Option<Camera>>>`, because the paint phase cannot mutate the entity
      it is painting; `camera()` reports the user's or that last fit, discarding a fit
      whose `zoom` is `MIN_ZOOM` — that one came from a canvas with no size yet.
    - **One task, and it stops itself.** `graph_beat` is a single gpui task
      (`cx.spawn` + a `background_executor` timer, `TICK` 16 ms, `TICKS_PER_BEAT` 2 —
      two so a first graph settles in a couple of seconds and still reads as motion).
      It ends when `advance` reports the sim settled, and `graph_tick` ends it when no
      graph tab exists. That is the idling rule: a settled graph with drift off must
      draw **zero** frames, not one per tick. Tests never race the beat —
      `settle_graph` and `stop_graph_beat` take it down and step the sim synchronously,
      which is what makes the paint assertions exact.
    - **Painting is the raw API, and three layout jobs come with it.** One
      `PathBuilder::stroke` for every visible link (`LINK_WIDTH` 1.0 × zoom, never
      under `LINK_MIN_PX` 0.5 px, since a thinner path flickers as the sim moves),
      nodes grouped into colour runs by kind and drawn as rounded quads (an SDF
      disc), labels capped at `LABEL_CAP` 300 highest-degree-first with an alpha ramp
      over zoom 0.45→0.85 at 0.8× the note's text. Culling, colour runs and "what is
      too small to draw" are the three things a layout pass would have done by hand
      here.
    - **Two test traps worth remembering.** `painted_quads()` come back in
      *ScaledPixels* and the test window's scale factor is 2, so a 43.25 px disc is an
      87×86 quad — geometric filters need ±1 for squareness and ±2 for radius against
      half-width. And in the default `mocha` palette `tag == graph_node` and
      `graph_text == ui_dim`, so counting quads by colour cannot tell node kinds
      apart: count discs geometrically and assert colour *membership* as a set.
    - **The app crate does not depend on petgraph.** Edges are enumerated with
      `graph.edge_indices()` and `graph.edge_endpoints(e)` — inherent methods. The
      friendlier `edge_references()` needs the `EdgeRef` trait in scope, and pulling
      petgraph into the app to spell it would make the index stop being the only thing
      that speaks it.
    - **The camera is session state, not config** (`GraphSeat { pan, zoom }` beside
      `Tab.camera`), which follows the rule that a view the user did not choose to
      persist is not a setting. `Tab` and `TabState` lost `Eq` on the way, because a
      camera carries `f32`.
    - **Deferred on purpose (and where they landed):** the interactions — wheel zoom
      anchored at the cursor, background pan, node drag-and-pin, click to open, hover —
      arrived in Task 7, which is what `GraphNode.path` was waiting for; the filter panel
      and colour-by-tag via `hues::TagHues` (Task 8, with the filter going into the
      session file too); the `graph` keymap's own keys (`+`/`-`, `f`, `Enter`) also came
      with Task 7; the sim running on a thread rather than on the beat is still deferred.

36. **The graph takes the pointer: what a view may call back into** — P3.4 Task 7
    (2026-11-02).
    - **The view holds a `WeakEntity<Workspace>`, and the doors it calls must never
      touch the view.** The simulation and the notes are the window's, so a node drag
      and a click have to reach them from the view's own mouse handlers. Those handlers
      run with the `GraphView` entity already borrowed, so a window-side method that
      called `view.update(…)` would be a second borrow of the entity that is calling and
      gpui would stop. `graph_drag_node` / `graph_release_node` / `graph_open_note` are
      therefore written to mutate the sim and the tabs only; the frame gets its new
      picture from the beat on the next tick, which a drag keeps hot. Opening a note is
      safe for the same reason — `open_note` moves the frame to a note tab and never
      touches the graph view.
    - **Hover and the keyboard's choice are two fields, not one.** `hover` is the
      pointer's and `selected` is `h`/`j`/`k`/`l`'s, and `enter` takes the keyboard's
      when it has one. They cannot share a field because gpui reports nothing as hovered
      while the last input was the keyboard (`Hitbox::is_hovered`), so a keyboard user
      would have nothing to open. `f`/`+`/`-`/arrows/`hjkl`/`enter` are bound only in
      the `graph` context, which is the whole reason that context exists.
    - **A node drag pins, and shift means stay pinned.** An unpinned node is fought by
      every force in the layout, so an unpinned drag is the pointer and the springs
      both moving the same body. `drag_node` zeroes the velocity, pins, and re-heats to
      0.3 so neighbours follow rather than the graph throwing itself apart; release
      unpins unless shift was held, which is how a graph gets arranged by hand.
    - **The frame carries its own `Grid`.** The pointer asks "which node is this?" on
      every move, and scanning a few thousand nodes to answer one is the cost that only
      shows up on a big vault; core's own note on `Grid` says rebuild it per painted
      frame, so `GraphSim::frame` builds it with the nodes it indexes (cells ≈ 2× the
      largest radius). The hit bound is the largest node's radius plus 3 px of slop in
      world units, and the candidate is then checked against **its own** radius, so the
      slop makes small dots clickable without letting a click land on a node the pointer
      is nowhere near.
    - **A frame with a different node count drops the selection.** The index renumbers
      its arena on a structural change and the slot order that comes back is not the one
      that went in, so keeping an index-based hover across that would silently point at
      a different note. Same count means the same graph (Task 6's identity rule), so the
      selection survives that.
    - **gpui's mouse surface, as this revision actually has it:** `on_scroll_wheel` (not
      `on_mouse_wheel`), `on_mouse_up_out` for a button released outside the canvas —
      without it a node is left pinned to nothing — and `track_mouse` is not needed for
      move handlers. In tests, `VisualTestContext`'s mouse methods take **no window
      handle** (the 4-argument versions belong to `VisualTestAppContext`), and
      `simulate_event` takes a bare `ScrollWheelEvent`. Wheel sign: a positive `y` delta
      is scrolling down, so zooming in is the negative one — pinned by the test that
      checks the world point under the cursor does not move.
    - **A repeating timer needs the test `Clock`, not `run_until_parked`.** The beat
      re-arms its 16 ms timer, and `run_until_parked` alone left the layout unsettled;
      `Clock(cx.executor()).pause(cx, Duration::from_secs(10))` advances the fake clock
      and runs the loop to rest. That is also what let the idling rule be tested end to
      end: `the_beat_runs_the_layout_to_rest_and_stops` asserts the beat is running when
      the tab opens and gone once the sim has cooled.
    - **A cone search with nothing in it keeps the selection.** `Grid::in_cone` returns
      `None` when no node is within ±30° of the direction, and dropping the selection
      then reads as the key doing nothing; `select` falls back to the node it had, which
      also makes the first press of any direction choose the node nearest the middle of
      the canvas.
    - **Deferred on purpose:** the right-click menu (one popup slot, and the checker
      owns it), creating a note by clicking a ghost (the same open thread as an
      unresolved link in prose), Obsidian-style dimming of everything *except* the
      hovered node's links — that needs a colour per link, and one path per colour is
      the deal this renderer made — and the filter panel (Task 8), which will make the
      hit test pass its visibility mask to the grid.
37. **A filter the window owns: the graph's strip, and where a key context may sit** —
    P3.4 Task 8 (2026-11-02).
    - **The filter belongs to the window, not the tab, because its mask gates the
      physics.** Core's `filter::apply` answers with a bitmask over `NodeIndex::index()`,
      and `GraphSim::build(index, previous, visible)` slots only the nodes that mask
      allows and drops any edge whose ends are not both slotted. That is the difference
      between a filter and a dimming: a hidden note takes part in neither the forces nor
      the paint, so the layout it left behind closes up. It also means the mask has to be
      computed once per change and fed to both the sim and the counts, which is what
      `graph_visibility` is for.
    - **The counts row describes the screen, not the vault.** `graph_summary` counts the
      nodes the mask lets through and the edges whose both ends are visible, so "2 notes"
      sits above a picture of two discs. A row that reported the vault while the picture
      showed a filtered corner is a row nobody believes.
    - **gpui's key context is the focused element's ancestors, so the strip is a sibling
      of the canvas.** `key_context("graph")` and `track_focus` used to be on the tab's
      root div; they are now on the canvas wrapper, and the strip is a separate div with
      `key_context("graph-filter")` and its own `FocusHandle`. A nested context would have
      put `hjkl`, `f`, `+` and `-` in the stack under the search field, and a query could
      not have contained a single one of those letters. The test that pins this types
      `aj` into the field and asserts the picture went empty rather than a node being
      chosen. Action handlers stay on the root div — gpui bubbles a dispatched action from
      the focused node up through its ancestors — so the graph's own handlers still see
      everything while the canvas has the keyboard.
    - **Chips and a field cannot share bare letters.** The three toggles are mouse chips
      and, for the keyboard, `alt-o` / `alt-x` / `alt-t`. A bare `o`/`t`/`x` in the
      `graph-filter` context would be unreachable anyway — printable keys go to the input
      handler, not the keymap — but binding them would also have made them impossible to
      type. The chip labels say what is *shown*, so "missing" on is core's
      `existing_only` off.
    - **The filter door returns instead of pushing.** `graph_set_filter` is called from
      the view's own handler, where the `GraphView` entity is already borrowed, so it
      cannot `view.update(…)` the way `refresh_graph` does. It re-slots the sim, recounts,
      starts the beat, and hands `(summary, frame)` back to the caller, which stores them
      itself. `refresh_graph` is split in two for exactly this: `rebuild_graph` is the
      window's half, and only the note-change path pushes into the view.
    - **The filter is session state, not config.** Same ruling as the camera: a decision
      made inside a window is not a setting to edit by hand. `GraphFilterSeat` is written
      only when it differs from everything-on, so an absent field means the default and a
      session file written before the strip existed restores a whole graph. `folder` is
      M3's scope and is in neither the seat nor the panel yet.
    - **A search line is a filter, not a command.** Every path that edits the field — the
      input handler, `backspace`, `delete`, `ctrl-backspace` — ends in `sync_search`, which
      pushes the query and re-heats, so the picture narrows as it is typed. `enter` and
      `escape` are one action (`GraphFilterClose`) because there is nothing for `enter` to
      accept that `escape` would undo; the query stays in force either way, and reopening
      the strip shows what is filtering. An empty line filters nothing, which is core's
      own rule, so clearing the field brings the whole graph back.
    - **Deferred on purpose:** folder scope (M3), colouring *notes* by tag (core's
      `TagHues` is ready; it belongs to a colour-by-tag option), illumination mode (M5f —
      the same fuzzy match, drawn dim rather than removed), and a chip that can be dragged
      to reorder the strip. The chips' click path is exercised only through the same state
      the keys drive; a headless click on a chip needs its painted bounds, which is more
      test machinery than the assertion is worth.

38. **The graph tab on a real window: five findings, one of them in core** —
    P3.4 polish (2026-11-02).
    - **Core's `Grid` has no answer for a query outside the box it was built from, and
      the graph's own edge nodes are on that box.** `Grid::build` takes the positions'
      bounding box as its origin and extent, and `cell_of` returns `None` for any cell
      outside it, so `nearest` answers "nothing" — not "nothing near", but "nothing" —
      for a point a fraction past the edge. Framing the graph to fit puts its extreme
      nodes exactly on that edge, and `to_screen` → `to_world` lands a hair outside it,
      so the bottom-most node could not be hovered, dragged or clicked. Fixed app-side:
      `GraphFrame` carries the layout's `bounds` (one pass in `sim::frame`) and
      `node_at` asks again from the nearest point inside them, keeping the distance check
      against the pointer's real position so a far click still misses. **The better fix
      is core's:** clamping the cell in `cell_of` (or padding the box by one `cell` in
      `build`) removes the whole class, and the app's workaround can stay as a belt. This
      is a request for the graph track, not an edit — `core/src/graph/**` is its file.
    - **gpui's wheel delta is positive downward.** Its own scrollable div does
      `scroll_offset.y += delta.y`, and the Wayland backend emits
      `value120/120 * axis_modifier * SCROLL_LINES`, so a positive `delta.y` is "the wheel
      went down" on every backend. The graph was negating it, which read as reversed.
      Ruled: **scrolling down zooms in**, with the zoom still anchored at the cursor. One
      sign in `canvas_wheel` if the user ever wants it back.
    - **Multiplying a text colour's alpha into a dark background reads as black.** The
      labels were `graph_text` (mocha subtext0, `0x6c6f85`) at an alpha ramped by zoom;
      at 0.3 the blend lands around `0x353648` on the `0x1e1e2e` canvas — a smudge. The
      fade still decides *whether* labels are drawn (it returns early below 0.02), but
      `LABEL_ALPHA_FLOOR = 0.6` bounds how quiet the drawn ones get. Worth remembering for
      every future alpha in the graph: opacity is a *how many* control, not a *how quiet*
      one.
    - **A tab with two keyboards has to say which one is live.** `active_focus` handed the
      graph tab's `focus_handle` to every "give the keyboard back to wherever the user was
      working" path, so returning to the graph with the mouse left the filter strip drawn
      and deaf. `GraphView::focus_target` is the one question — strip open or not — and a
      `on_mouse_down` on the strip's own div takes the field for a press that lands
      between the chips. (`div().on_click` needs an `.id(…)`; `on_mouse_down` does not.)
    - **A stop on the jump chain is a place, not a note.** `Jump::path` became
      `Option<PathBuf>` in both the window and the session file (`None` is the graph),
      and `seat_jump` is the single question both `record_jump` and `step_jump` ask —
      `record_jump` used to bail whenever there was no note on screen, which is exactly
      when leaving the graph happens. `step_jump` answers a graph stop with `open_graph`,
      which reuses the tab and its camera; the camera is not stored twice. The live
      channel names the stop `"graph"`, the same word `live_note` reports for `view`.
      `forget`/`rename` compare `path.as_deref()`, so a deleted note cannot erase the
      graph's entry.
    - **The frame counter is temporary and knows it.** `graph/bench.rs` counts the
      canvas's paint calls over a rolling second and reports fps and mean paint ms in the
      counts row, so P3.4's exit criteria (≈60 fps while the layout moves, zero frames at
      rest) can be checked on the new `examples/graph/` fixtures without a profiler. It
      rolls its window on read too, so an idle graph says `0 fps` rather than the rate it
      last held; it cannot redraw the number while nothing is drawing, because there is
      deliberately no timer behind it. **Delete the module** once the criteria are
      verified on a big vault.

39. **The 1k/5k graph vaults: a diverging layout, and the allocation that followed** —
    for the graph track (2026-11-03). Reproduced headlessly; nothing here is fixed in
    `core/src/graph/**`, which is that track's file.
    - **The simulation flies apart on the big fixtures.** Driving the app's own path
      (`GraphSim::build(index, None, &visible)` then `advance(2)` in a loop, which is
      exactly what the beat does) on `examples/graph/1k` (1088 nodes) and `5k` (5261),
      the layout's bounding box grows about **10× per tick**:

      | tick | 1k span (world units) | 5k span |
      |---|---|---|
      | 0 | 3.0e3 | 7.0e4 |
      | 2 | 3.7e5 | 8.2e8 |
      | 5 | 2.6e8 | 5.1e14 |
      | 8 | 4.3e10 | 1.2e20 |
      | 13 | 2.1e12 | — |

      Positions stay finite, `settled()` stays false, and the span later bounces back
      down again (1e12 → 6.7e8 → 2e10), which is why a single `advance(400)` looked sane:
      a snapshot taken at the wrong tick shows a normal-looking layout. The 100-note
      fixture settles fine, so it scales with node count. The app passes
      `SimParams::default()` unchanged, and the current defaults (`repel: -200`, chosen
      2026-11-02 for label spacing) are the most likely lever — worth a probe at 1k and
      5k before the next spacing change. **(Corrected by the graph track's A/B,
      2026-11-03: not the repulsion — uniform-strength springs diverge at -90 AND
      -200, and degree-divided springs settle at both. The divergence predates
      fd3e093; see the resolution bullet below.)**
    - **The OOM was the hit-test grid, not the sim.** `Grid::build` allocates one
      `Vec<u32>` bucket per cell over the positions' bounding box, so with a cell sized
      off the node radii (≈47 world units) and a span of 1e9 the bucket count is
      ~1.2e10 and the allocation request is ~2.9e11 bytes — the user's
      `memory allocation of 238712440896 bytes failed`. Fixed app-side in
      `graph/sim.rs`: the cell is never smaller than one `GRID_MAX_SPAN`th (512) of the
      layout, so the grid is at most ~512² buckets. Measured with the same loop: RSS
      stays at 22 MB (1k) and 26 MB (5k) with a span of 1e19, where it used to die at
      tick 3. A `debug!` line names it when the bound kicks in.
    - **Still open for the graph track:** the beat only stops when the sim settles, so a
      diverging layout runs at 60 fps forever. Either a velocity clamp / force cap in
      core's `step`, or the app refusing to keep ticking a layout whose span is growing
      monotonically. The second is a few lines in `graph_tick`; say the word and it
      lands, but the first is the real fix.
      **RESOLVED core-side (2026-11-03, graph track, `91930f2`):** the divergence was
      the spring law — per-node effective stiffness `sum strength*bias-share` reaches
      21.8 on tag hubs (maxdeg 468) against the explicit-Euler stability bound
      `2(1+d)/d = 5.33` at damping 0.6, so the integrator oscillates with growing
      amplitude (the eigenvalue goes negative past the bound — the span bouncing
      1e12 → 6.7e8 → 2e10). `apply_links` now divides each spring by
      `min(deg_a, deg_b)` — d3's actual law, the one `link_strength`'s doc already
      promised — capping per-node stiffness near `link_strength` for any shape; and
      `integrate` clamps |vel| to 2000/tick (a healthy 5k settle peaks ~850, so it
      never binds; it turns any future blow-up into the linear growth the app's grid
      bound already survives). Regression test: `the_1k_fixture_settles_and_stays_bounded`
      (core, non-ignored). The 1k/5k fixtures now settle; the beat stops on its own.
    - **Repro recipe** (a scratch `#[test]` in `tests/graph/`, deleted after use): open
      the vault with `Vault::open`, `GraphIndex::build`, `GraphSim::build`, then
      `advance(2)` + `frame()` in a loop printing `(hi-lo).max()` per tick. Run the test
      binary under `ulimit -v 4000000` so a runaway allocation fails fast instead of
      swapping the machine.

40. **The file tree: closed by default, and what it costs to draw** — user request
    (2026-11-03).
    - **Every folder used to start open** (`Workspace::new` seeded `expanded` from
      `list_dirs`), which on a 5k-note vault is ~5k rows. `Workspace::render` calls
      `tree::build_tree` on **every frame** and `push_node` emits a div per visible row,
      so the debug-build crawl the user saw was thousands of laid-out rows per frame,
      not the vault scan. Folders now start closed; the session still remembers what the
      user opened, and `expand_ancestors` opens the path to the note the window came back
      with so the restored note is a row that exists.
    - **Parked follow-ups, in order of value:** cache the built tree instead of
      rebuilding it per frame (it only changes when `entries`/`dirs` do); virtualize the
      sidebar's rows so a fully-opened big vault costs a screenful rather than the vault;
      and scroll the active note's row into view.

41. **Opening the graph on a big vault stopped freezing the window** — user request
    (2026-11-03). Split in half with the graph track: the scan's own speed is theirs
    (`Vault::resolve_link` and `core/src/graph/index.rs`, in flight as this lands); the
    window's posture around it is mine.
    - **The freeze was one synchronous call.** `open_graph` ran `GraphIndex::build` on the
      window's thread: every note read from disk and every wikilink resolved, which on the
      5k fixture is ~19.6k links × 5k entries × two passes (exact path, then a
      case-insensitive stem pass that allocates per entry) — and ghosts pay both passes and
      miss. The sim and the beat were never the problem: `pump_graph` ticks on the main
      executor between frames.
    - **The app half (done):** the tab opens first, `start_graph_build` puts the scan on
      `cx.background_executor()`, and `graph_index_arrived` installs the index, refreshes
      the view and pumps the beat. The scan takes its own `Vault` (a `PathBuf` in a
      `#[derive(Clone)]` struct) and clones `entries`/`attachments` — the file tree's
      in-memory lists, so handing them over reads nothing. `Workspace::graph_build` is both
      the in-flight guard and what the counts row reads: "Building the graph…" rather than
      an empty canvas, and the status line says `graph: building…`.
    - **The part that would have been a silent bug:** the scan is a photograph of the disk
      taken seconds before its answer. `graph_changes`, `graph_note_saved` and
      `graph_note_removed` now queue into `Workspace::graph_pending` (`GraphChange::Saved /
      ::Removed`) while a scan is in flight, and `apply_graph_change` folds the queue into
      the fresh index as it lands. Without it, a link typed during a slow build stayed
      invisible until something else forced a rebuild.
    - **Test harness finding, worth remembering:** gpui's test executor is only pumped by
      a simulated keystroke. Every graph test that opens the tab with `space g` got the
      scan for free; the two that reach it through a **session restore** did not, and were
      asserting against a graph still on its way. `scan_landed` (`cx.run_until_parked()`) is
      now in `tests/graph/mod.rs`, and `paint()` pumps too. `open_graph_now` is the hook for
      tests that need to look at the gap *before* the scan lands.
    - **Not fixed here, and not mine to fix:** the build's wall-clock time. The graph track
      has the resolution-map half (path→entry and lowercase-stem→entry built once per build
      instead of a linear scan per link, ~2×10⁸ comparisons → ~2×10⁴ hash lookups). Until
      that lands a 5k vault still takes seconds to appear — it just no longer takes the
      window with it. `tracing::info!` now logs `nodes` and `took_ms` per scan, so the
      question "how long does my vault take" has an answer in the log.
      **Landed 2026-11-03 (`83d98aa`): 18.17 s → 89 ms on the 5k fixture.**
    - **API follow-up, same day (user authorized the app track to edit the graph API for
      this):** `GraphIndex::set_note` kept a `_vault: &Vault` parameter purely so call sites
      would not break mid-flight; the `LinkResolver` replaced the scans that needed it. It is
      now gone — `set_note(path, text, notes, attachments)` — and the app's three call sites
      and core's own test follow. `GraphIndex::build` still takes the vault: it is the one
      that reads the notes.
    - **The other thing their change made loud:** `Vault::resolve_link` /
      `resolve_attachment` are the *single-link* conveniences, and each one builds the four
      lookup tables per call. `image::plans_by_row` calls it once per embed line, and it
      runs on **every editor render** (`editor/render.rs`), so a note with a dozen embeds on
      a 5k-attachment vault was building 48 hash tables per keystroke. It builds one
      `LinkResolver` for the note now. `Workspace::follow_link` still uses the convenience —
      one call per link followed is the right tool there.
    - **Still open for the graph track:** `graph_changes` folds a watcher burst in by
      calling `set_note` once per changed note, and `set_note` rebuilds the tables each time
      — O(changed × entries) on the window's thread. A paste of fifty notes into a 5k vault
      is fifty table builds. A batch `set_notes(&[(path, text)])` would make it one.
      **LANDED core-side (graph track, same day):** `LinkResolver` in `vault.rs` — the
      resolution rules now live in one table-based place, `Vault::resolve_link`/
      `resolve_attachment` delegate to it, and `GraphIndex::build` builds the notes and
      attachments tables once. Measured on the 5k fixture (release): build **18.17 s →
      89 ms** (scan+resolve 18.18 s → 34 ms; the remaining ~90 ms is the 5k file reads).
      A 5k vault now appears essentially immediately; `took_ms` in the log should say
      single-digit hundreds. `Vault::backlinks` got the same one-resolver-per-call shape.
      Drift guard test: `link_resolver_ties_suffix_and_attachment_rules`.

42. **The graph's paint phase, measured and then made 4.6× cheaper** — user request
    (2026-11-03). "Figure out how to benchmark and optimize the painting algorithm", plus
    two things they saw in a screenshot: link lines bleeding over the rest of the app, and
    note labels that were **still** near-black after two earlier attempts at them.
    Landed as `ec806d6`.

    ### The bench, and the trap in it
    `crates/app/src/tests/graph/paint_bench.rs` — ignored tests, because a wall-clock number
    from one machine is not an assertion. `cargo test -p shale-app --release -- --ignored
    --nocapture graph_paint` (or run the release test binary directly). It paints one
    `GraphFrame` in a window of its own, so the numbers are the graph's rather than the file
    tree's or the editor's, and prints **primitive count and what survived culling beside
    every timing** — those do not move with the machine, the timings do.
    - **Release, always.** A debug build measures 5–10× the work and its fixed costs do not
      scale the same way, so a debug number points at the wrong things.
    - **A `div().size_full()` at the root of a gpui test window resolves to height 0** (its
      parent chain has a definite width and an automatic height), and `canvas` has no
      intrinsic height either. A zero-height canvas culls everything and the bench reports
      fixed overhead as if it were the workload. Fix: `.w(…)/.h(…)` from
      `window.viewport_size()` on the div **and** `.size_full()` on the canvas element.
    - **The first version of this bench lied about the links.** Its prepaint closure called
      `Camera::fit` over every node each frame, which the live tab does once and then caches.
      That read as "the link scan costs 1.4 ms even at 10×"; with the framing cached it is
      **0.03 ms for 18843 edges**, and the real link cost is tessellation. If a bench and a
      production path differ, the bench measures the difference.

    ### The labels were never an alpha problem
    `TextRun::default().len` is **0**. gpui colours shaped glyphs by walking the decoration
    runs it was handed and steps over a run that covers no bytes, which leaves every glyph at
    the line painter's initial colour — `black()` (`gpui/src/text_system/line.rs:554`). So
    `label_runs` handing over a default run meant the labels were black whatever the palette
    asked for, on every zoom, since the day they were drawn. Both earlier diagnoses were
    wrong: the 0.6-alpha-blending-into-`graph_edge` story and the count-ramp story. The ramp
    stays (it is about how many nodes are worth naming at a zoom where they cannot be read),
    but its comment now says the near-black was never an opacity effect. `label_runs` sets
    `len: text.len()`, and because this gpui has no `painted_text()`, the unit test pins the
    run itself: `a_label_run_covers_the_whole_label`.

    ### The bleed, and gpui's path vertex ceiling (a real bug, not a slow one)
    - The canvas paints in window-absolute px with no clip, so a link whose ends were
      outside the pane was drawn across the file tree and the tab bar. `paint_graph` now
      wraps everything in `with_content_mask(Some(ContentMask { bounds }))`. The test has
      teeth: with the clip removed, a disc's `content_mask.bounds` is the whole 3840×2160
      window instead of the pane. (`Quad.content_mask` is not an `Option` — that is what
      makes the assertion possible. Paths and text are **not** in `painted_quads()`.)
    - **gpui tessellates every path into lyon's `VertexBuffers<Point, u16>`.** Past 65535
      vertices lyon answers `TooManyVertices`, `PathBuilder::build()` returns `Err`, and gpui
      draws *nothing at all* for that path. One path for the 5k vault's 18843 links is 75372
      vertices — so above ~16k visible links the graph had **no links**, and a warning in the
      log nobody was looking at. Links now go to the scene in batches (`StrokeBatch`), with
      the ceiling asserted by a `const _: () = assert!(…)` rather than assumed.
    - The exchange rate, from `the_path_vertex_ceiling` (ignored): a stroked two-point
      subpath is **exactly 6 vertices at any width** (10922 is the exact ceiling); a filled
      disc is radius-dependent — 21 vertices at r=0.25, 33 at r=1, 73 at r=4, 184 at r=12 —
      because lyon subdivides arcs to a fixed tolerance.

    ### What the optimization was
    5k fixture (5261 nodes, 18843 links), whole frame, ms per paint phase:

    | zoom | before (quads, lyon links, no layer) | after |
    |---|---|---|
    | 1.0× (whole vault) | 14.8–19.0 | **3.2** |
    | 3.0× (a neighbourhood) | 3.5–5.2 | **1.7** |
    | 10.0× (one note) | 1.2–2.2 | **1.1** |

    - **`Window::paint_layer` is the big one.** gpui gives every primitive a draw order by
      searching the scene's `primitive_bounds` (`BoundsTree`, `gpui/src/scene.rs:87` →
      `bounds_tree.rs:120` `find_max_ordering`), and that search is **not linear in the
      primitive count**: 4768 discs cost 11.6 ms of it (2.4 µs each) where 1151 of the same
      discs cost 1.9 ms. `paint_layer(bounds, …)` is gpui's own way of saying "this batch
      shares a draw order" — one insert instead of a batch's worth of searching.
    - **…and the first version of it was a bug, because of what "shares a draw order" means.**
      The claim above — that `Scene::finish`'s stable `sort_by_key` keeps insertion order inside
      a layer — is true of the *arrays*, and useless: what actually sequences the frame is
      `BatchIterator` (`scene.rs:288`), which sorts the heads of the eight primitive arrays by
      **`(order, kind)`**. Give a whole view one order and the kind breaks the tie, and
      `PrimitiveKind` runs Shadow, Quad, Path, Underline, Sprites, Surface — so every link (a
      path) was drawn on top of every node (a quad), covering the nodes they hang off. It only
      surfaced now because before the batching fix a whole-vault view had **no links drawn at
      all** (the vertex ceiling), so there was nothing to be on top of. The fix is one layer
      **per phase** — links, the chosen node's links, nodes, labels — which costs four inserts
      a frame instead of one (measured: 3.33 ms against 3.18 at whole-vault zoom; nothing) and
      gets increasing orders, because each layer's bounds overlap the last and
      `BoundsTree::insert` answers max-intersecting-order + 1. Inside the nodes layer the hover
      ring and the fills are all quads, so insertion order does hold there and the ring stays
      under the fill. Pinned by `layers_are_painted_in_the_order_they_were_opened`, which paints
      two quads in one layer, one in a later layer, one in none, and asserts the orders come out
      in that sequence — paths are not in `painted_quads()`, so the mechanism is what can be
      tested rather than the graph's own stacking.
    - **Hand-tessellated links.** A butt-capped straight segment *is* a quad; lyon's stroke
      tessellator runs a sweep line over the whole path to discover that (0.45 µs a segment,
      18843 of them). `PathBuilder::build_path` is public and is the very function gpui's
      tessellators hand their results to, so filling the buffer ourselves and handing it over
      produces the same path the engine would have built — gpui's format, from its front
      door. `cull_mode: None` in `gpui_wgpu`, so the triangle winding is not load-bearing.
      lyon is now a direct dependency of `shale-app` for the buffer type; it was already
      compiled into the binary through gpui.
      `stroke_quad` is a free function with its own test (`a_link_is_a_quad_the_width_of_its_stroke`:
      corners perpendicular, exactly `half` off the line, shoelace area = length × width,
      degenerate → `None`) because wrong geometry here still draws *something*.
    - **Batch size is a tuning knob, measured:** `LINKS_PER_PATH` 15133 → 7.6 ms, 4000 →
      4.9, **1000 → 4.6**, 500 → 6.2. The batch's vertex buffer is the allocation that costs;
      665 KB per path goes to fresh pages every frame, 88 KB stays in the allocator.

    ### Measured and rejected, kept as bench rows
    - **Nodes as one filled path per colour** (1 primitive instead of 4768): 25.8 ms against
      11.8. lyon tessellates every disc and gpui copies the vertex buffer into the scene
      (`Path` is cloned into the scene, then scaled — 32 B per vertex, 3 vertices per
      triangle). Fewer primitives is not automatically cheaper when the primitives are
      expensive to build.
    - **Clipping links to the pane with Liang-Barsky** instead of their bounding box: at 10×
      it rejected 8% of them (3262 boxes in view, 3003 actually crossing) because a hub's
      links are long and cross the pane from off-screen, and the four divisions per edge cost
      more than the drawing it saved. The box test stays.

    ### Where the cost is now, and what would move it next
    At whole-vault zoom the frame is ~3.2 ms: links ~1.9 (18.5k of them, ~10 MB of path
    vertices per frame between `build_path`, `Path::scale` and the scene's clone), nodes ~1.0
    (4768 quads), labels and hover ~0.5. At the zooms the user lives at it is 1.1–1.7 ms.
    - **A paint cache** is the remaining big lever: when neither the frame nor the camera
      moved (hover, selection, an unrelated repaint), the link geometry is the same path and
      could be reused instead of rebuilt. It wants a revision counter on `GraphFrame`.
      **Done in thread 43 — and it wanted no counter:** `Rc::ptr_eq` on the frame the view
      already holds is the revision, because the simulation ships a fresh `Rc` per frame and
      never edits one.
    - **The in-app readout** (`crates/app/src/graph/bench.rs`, the `fps` / `ms paint` counts
      row) is now redundant with the bench. Parked as a question to the user. **Answered:
      keep it** — the user asked for it by name. It is what they watch while moving around a
      real vault, and the bench cannot see a real vault.
    - The bench's `LAYER` / `NODES_PATH` / `LYON_LINKS` rows exist so each of the trades
      above can be re-measured rather than re-argued.

43. **The graph's paint cache, and the two things the sweep kept hiding** — user request
    (2026-11-03). "Go ahead and work on the paint cache."

    ### The cache
    `crates/app/src/graph/cache.rs`: one `Cache` per `GraphView`, in a cell for the same
    reason the canvas bounds and the frame counter are — the paint phase cannot reach into
    the entity it is painting. It holds the tessellated link paths under a `Key` of
    (`Rc<GraphFrame>` compared **by identity**, `Camera`, canvas `Bounds`).

    - **No revision counter.** Thread 42 predicted `GraphFrame` would need one; it does not.
      The simulation builds a fresh frame and the view holds it in an `Rc`, and a frame is
      never edited in place, so `Rc::ptr_eq` answers "the same picture?" for two pointer
      reads. A counter would have been a field to keep correct, and a frame whose nodes
      moved without the counter moving would have painted the old links.
    - **The policy is the part worth reading.** The *first* paint for a key is not cached
      (`Cache::worth_keeping`): while the layout settles, every frame is a new key, so
      keeping each one would clone ~3.6 MB of vertices into a batch the next tick throws
      away — on the frames that already carry the tightest budget in the tab. A key seen a
      second time is the picture having stopped moving, which is exactly when the next
      repaint is likely to come from somewhere else in the window: the counts row's `fps`
      readout notifies once a second, a hover change notifies, the tab bar and the review
      strip notify into the same frame. Pinned by `a_settling_layout_never_fills_the_cache`
      and `a_cached_batch_answers_only_its_own_picture`.
    - **Links only.** They are 76% of the layered frame and the only phase a hover change
      leaves untouched. The nodes are 0.7 ms and the hovered node is one of them, so caching
      them would discard the cache on precisely the repaints that are already cheap.
    - Costs about 3.7 MB held per view (19 batches × 6000 vertices × 32 B). The 5k paint
      bench peaks at 55 MB.

    ### What it buys, and what it does not
    Paired A/B on the 5k fixture (`graph_paint_cache_pays_for_itself`, three runs, fastest
    of three rounds each):

    | zoom | whole frame, cold | whole frame, cached | links, cold | links, cached |
    |---|---|---|---|---|
    | 1.0× (whole vault) | 2.55–2.85 ms | 2.11–2.46 | 1.77–1.92 | 1.59–2.32 |
    | 3.0× (a neighbourhood) | 1.33–1.37 | 0.89–0.93 | 0.86–0.90 | 0.44–0.48 |
    | 10.0× (one note) | 0.99–1.01 | 0.67–0.70 | 0.52–0.54 | 0.25–0.29 |

    It buys **15% at whole-vault zoom and 30–35% closer in**, which is much less than the
    70% the tessellation alone accounts for — and the reason is the gotcha about vertices
    being copied three times a frame: `Window::paint_path` scales the path for the device
    factor and `Scene::insert_primitive` clones it into the scene's array, so replaying a
    cached path still moves 192 KB a batch. The cache removes the culling pass, the per-link
    arithmetic and the batch allocations. It cannot remove the drawing, and gpui's API does
    not let anything remove the copies.

    ### The measurement was the hard part
    The sweep's first verdict on this cache was that it made the links **54% slower** while
    making the whole frame 30% faster — a pair that cannot both be true. The sweep is not
    trustworthy for differences: the same code measured in two of its rows came out 20% apart
    (`nodes` was 11.0 ms, 13.7 ms and 21.4 ms in three runs of unchanged code), on a machine
    at load average 10. What fixed it:

    - `graph_paint_cache_pays_for_itself`: **one window, one picture, variants alternating
      round by round**, so whatever the machine is doing to its own speed lands on every side
      of the comparison. Every claim in the table above comes from it.
    - `ROUNDS` (fastest kept, not the mean) and a **cache-hit count printed beside the
      timings**, because a cache that is not hitting is not slow, it is absent, and a timing
      alone cannot tell the two apart.
    - The sweep still exists for reading one row at a time — what each phase costs, what
      survives culling — and says so in its own doc comment.

    ### The other 30%: `Path::push_triangle` does not inline across the crate boundary
    While the A/B was still noisy, the direct `Path` build (thread 42's hand-tessellated
    links, written through `push_triangle` instead of lyon's buffers) looked like a 9%
    regression. It was not a wash: it was **30% slower than the lyon route it replaced**,
    and the reason is that `PathBuilder::build_path` calls `push_triangle` *inside* gpui,
    where it inlines, while the renderer calls it across a crate boundary, where it does not
    — six calls a link, 18.5k links.

    So `LinkPaths` writes the six `PathVertex`s into `path.vertices` (a public field) and
    grows `path.bounds` itself, which is exactly what `push_triangle` does. Paired A/B at
    whole-vault zoom: **2.44–2.53 ms through `push_triangle`, 1.77–1.92 ms writing the
    vertices**; at 3× 1.23 → 0.86; at 10× 0.70 → 0.52. `a_hand_built_link_is_the_path_gpui_
    would_stroke` now compares the renderer's own builder against gpui's stroked path
    vertex-for-vertex — count, bounds, normals, deduplicated corners — so the shortcut is
    only allowed to be exactly the shape gpui would have made. `the_last_links_of_a_frame_
    are_not_left_in_the_batch` pins the batch boundary, which used to be guaranteed by a
    `Drop` impl and is now guaranteed by `into_paths`.

    `LINKS_PER_PATH = 1000` was re-checked after that change, because the batch's dominant
    allocation is now a 192 KB vertex array rather than lyon's 44 KB buffers: 512 and 2000
    both came out no better, so 1000 stayed.

    ### Where the cost is now
    Whole-vault zoom, 5k fixture: **2.3–2.6 ms a frame** (13.7 unlayered before thread 42,
    14.8–19.0 before any of it). Layered and cold, the phases are links 1.9, nodes 0.7,
    hover 0.15, labels 0.13, frame floor 0.12. Closer in it is 0.7–0.9 ms cached.
    - **What is left is mostly gpui's own copying**, ~11 MB of path vertices a frame at
      whole-vault zoom, which no cache can avoid through the public API. The next lever with
      room is drawing fewer links (level-of-detail past some zoom), and that is a visual
      decision, not a performance one — it belongs with the UI revision, not here.
    - `render.rs` is 920 lines and `paint_bench.rs` 933. Both are one addition away from the
      1000-line refactor line in `AGENTS.md`; the bench's ceiling-probe section and the
      renderer's node/label phases are the natural halves to split off when either crosses it.

44. **The design-language sweep: six steps over the whole app** — user request (2026-11-03).
    "Hit the whole app. Be careful and methodical." `design-language.md` §11's sweep, run in
    its own order. Six commits; every step landed green, and the app's test count went 388 →
    390 with core 441 → 442.

    ### What landed
    1. **Palette roles** (`96a6224`). `agent`, `ui_disabled`, `graph_ghost`, `graph_tag`,
       `graph_attachment`, `diff_add/delete/changed` — 53 → 61 overridable keys, named in all
       20 built-ins, optional in TOML.
    2. **The contrast guard** (`6958252`). `theme::contrast::audit` holds the rules; the
       built-in test asserts it comes back empty and the app runs it when a palette is
       committed, putting the first finding on the status bar. Warns, never rejects.
    3. **State grammar** (`a1b744e`). See the drift list below.
    4. **Spacing and rounding** (`413dda6`). `SPACE_1..4`, and the checker's panel was the one
       surface using the raised triple's colours and none of its shape.
    5. **Motion tokens** and 6. **the glyph set** (`4432a76`), plus §6's chrome text sizes
       (`9260c4d`).

    ### The finding worth keeping: four families colour a tag like a note node
    `graph_tag` cannot be `tag` in the four Catppuccin flavours, nord, solarized-light or
    rose-pine: each paints a `#tag` in prose with the hue every note node already carries, so
    the graph's tag nodes were invisible. The audit now asserts the graph's four node kinds are
    four colours, which is the kind of rule a palette test can hold and a reviewer cannot spot.

    ### Where the doc and the code disagree, and which one moved
    - **§1's "computed fallback" was not built.** §1 says a new role falls back to a relative
      (`agent` to `accent`, `diff_add` to `callout_note`); the code names every role in every
      built-in and lets a user theme inherit from its `base`. A theme that overrides `accent`
      without `agent` therefore keeps the base's `agent`. Chosen deliberately: a derivation
      chain makes `theme export` ambiguous and makes the audit judge colours nobody picked.
      §1 now says this.
    - **§4's hover role is for chrome, not for a raised panel.** A popup row keeps
      `popup_hover_bg`, because §5's raised triple is `popup_bg` + `popup_border` + its own
      dim step, and §4 and §5 otherwise contradict each other. Written into §4.

    ### Drift the audit found, in order of how wrong it was
    - The file tree's **keyboard cursor borrowed the hover background**, so the row a vault edit
      would act on looked like the row the pointer was over. It carries `ui_active_border`
      now — every row carries a rule, transparent unless selected, or `j` would push the rows
      below down 2 px.
    - **`ui_active_border` was painted by nothing at all.** It is the focused field's edge and
      the graph canvas's rule now.
    - The graph's filter chips drew an off chip in `ui_dim` (a label's role) and an on chip in
      `ui_field_bg` (a text field's role) — the two roles made for those states went unused.
    - The tab bar left 6 px between tabs where it already leaves 4 px above and below.

    ### Still owed, and why they were not done
    - **§5 elevation, picker**: the picker's panel is `ui_bg` + `ui_border`, not the raised
      triple. Not a one-line fix — the contrast table judges `match_text` against `ui_bg` and
      `ui_active_bg` *as the picker's rows*, so moving the panel means moving those floors.
      Needs a ruling, not a sweep. The review strip is the same question (it is docked chrome
      today, and §5 lists it as raised).
    - **`ui_tab_bg` / `ui_tab_active_bg` are still unpainted.** Tabs obey §4 (`ui_active_bg`
      for the open one), so the tab roles stay reserved. §4 lists tabs; the palette cut roles
      for them. Unresolved.
    - **Rounding a fenced block or callout needs block boundaries.** Each row is its own quad,
      so rounding every row is a stack of pills and rounding only the block's ends needs the
      layout pass to say which row is first — it does not. Written into `style.rs` as decided
      rather than pending.
    - **§8's drawn glyphs** (callout marks, graph node kinds, agent presence) stay owed as each
      surface needs them; §11 puts the set before the marks, and the set has landed.

    ### Numbers
    `cargo test -p shale-app` 390 passed / 4 ignored, peak RSS **94.0 MB**. Core 442, 18.1 MB;
    mcp 35. Clippy still exactly the 7 pre-existing warnings; `cargo fmt --check` is clean for
    the first time in this thread (the formatter's outstanding diff in `workspace/mod.rs` rode
    along with the contrast-guard commit). The graph paint bench still runs and the cache still
    pays at every zoom.

45. **§13 and §15, and the unix gate** — user request (2026-11-03). "go ahead and knock out 13
    and 15 then. be sure to feature gate linux specific apis." Four commits: `b7fd9da` (the two
    §11 debts: picker elevation, tab roles), `dc12e86` (unix gating), `32db0bb` (§15), `692800a`
    (§13 window identity).

    ### What landed
    - **The picker is raised** (`b7fd9da`): `popup_bg` + `popup_border`, chosen row
      `popup_hover_bg`. The contrast table had been judging `match_text` against `ui_bg` and
      `ui_active_bg` *as the picker's rows*; those floors moved to the surfaces the rows are
      actually drawn on, and `ui_dim` on `popup_bg` became a pair the audit had never measured.
    - **The tab bar paints `ui_tab_bg` / `ui_tab_active_bg`.** An inactive tab was a bare row;
      the roles had been reserved and unused since the palette cut them.
    - **§15**: `base` chains through other theme files with a ring guard that names the ring;
      `mode = "dark" | "light"` with the inference from `bg`; `:theme export <name>`; an empty
      `appearance.theme` follows the desktop.
    - **§13**: `app_id = "shale"` (WM_CLASS / xdg app_id), the strata mark rasterised into the
      X11 window icon, `assets/shale.desktop` + `assets/shale.svg` + `assets/README.md`.

    ### The finding worth keeping: a light Solarized had its greys swapped
    Two new contrast floors failed only Solarized, and the light variant's failure was a bug
    rather than a tight squeeze: its `ui_dim` was `#93a1a1` (base1), which in a **light**
    Solarized is the family's *background* colour — the greys mirror when the variant flips —
    while `#586e75` (base01) is its quiet-content grey. Hint text had been drawn in a background
    colour, which is why it measured 1.5:1 on a raised chip. Fixed in the palette, not by
    lowering the floor. The dark variant's tab chip did move (base01 at 25% → 20% over base02),
    which is a genuine squeeze: a raised chip in a dark theme is lighter, and the quiet grey on
    it is what pays for that.

    A throwaway Python mirror of `contrast::audit` (parse the rule table out of `contrast.rs`,
    parse the colour literals out of the family files, print every flag for all 20 palettes)
    found both failures in one pass instead of one panic at a time. Worth keeping as a pattern;
    it was deleted after, per the no-scratch-files rule.

    ### The dependency question that cost nothing
    §15's follow-the-system needs a portal client. `cargo tree` showed gpui's Linux backend
    already links `ashpd` 0.13 (and `zbus`), and `image` 0.25 is there for the same reason, so
    both new dependency lines name crates the build already carries — same versions, same
    features as Zed asks for. No new download, no new code in the binary.

    gpui's own `App::window_appearance()` looked like the free answer and is not: on Linux the
    platform starts at `WindowAppearance::Light` and is only corrected once the portal replies,
    so trusting it paints a light palette on a dark desktop for the first moment of the window's
    life, and a machine with no portal stays light forever. §15 wants unreadable → dark, so
    `desktop.rs` asks the portal itself and treats "no answer" as its own case.

    ### Ruling: what "unset `appearance.theme`" means
    `Config::default().theme` is `mocha`, and the starter config writes that line, so the key is
    never actually absent. **An empty string is the unset marker**: `theme = ""` names no palette
    and follows the desktop. Making the *default* follow instead would have put a D-Bus round trip
    in every test window and changed what every existing vault opens in. Documented in the starter
    comment. Flagged because it is a reading of §15, not a literal one.

    `theme export <name>` takes the word `export` from the theme-name grammar, so a vault theme
    literally called `export` is a picker row and a valid `appearance.theme` but not a `:` name.
    Chosen deliberately and written in `ex.rs`; the alternative (only treat `export` as the
    subcommand when a name follows) makes `:theme export` a mystery.

    ### The unix gate, and what is still not true
    The whole unix surface turned out to be three places: the termination signals (`libc` +
    `signal-hook-registry`, now `[target.'cfg(unix)'.dependencies]` with `main`'s block behind
    `#[cfg(unix)]` — the flag they raise stays, because the window's poll of it is portable), one
    autosave test that makes a file unwritable, and `core::atomic`'s permission copy, which was
    already gated. The watcher polls rather than using inotify, the LSP client and the live MCP
    channel use `std::process` and TCP, and nothing touches `std::os`, sockets or a home-directory
    lookup. gpui's own backends are already target-gated upstream.

    **Cross-compiled, 2026-11-03**: the user installed the mingw toolchain and the
    `x86_64-pc-windows-gnu` target; `.cargo/config.toml` names `x86_64-w64-mingw32-gcc` as that
    target's linker. `cargo check` is clean for all three crates — core, mcp, app — and clean
    with `--all-targets` for the app, so the window tests compile there too. `cargo build -p
    shale-app --target x86_64-pc-windows-gnu` links `shale.exe`: `gpui_platform` takes
    `gpui_windows` once the linux-only `gpui_linux` is gated out, and `rusqlite`'s `bundled`
    SQLite compiles under mingw. The audit missed one thing: four dead-code warnings in
    `identity.rs`, because the mark is handed to a toolkit on Linux alone. The four items behind
    it now carry `cfg_attr(not(target_os = "linux"), allow(dead_code))` rather than being
    compiled out — the tests that keep the raster and `shale.svg` in step are the same tests on
    every platform.

    **Run under Wine, 2026-11-03**: Wine 11.20 Staging here is a WoW64-only build
    (`/usr/lib64/wine-wow64`), and its first `wineboot --init` spins forever in `rundll32
    setupapi,InstallHinfSection DefaultInstall` (220 s of CPU when we looked) and again in
    `Wow64Install`. Killing each step as it appears lets init finish; the prefix at
    `target/wine-prefix` is reusable and `target/winefix.sh` is the loop that got there. The
    `shale-core` test binary then runs: **437 passed, 7 failed, 10 ignored**. The app's window
    tests were not run — `gpui_windows` needs a desktop, and Wine's `explorer.exe /desktop` is
    part of what hangs on the way in. A Windows build would still need the console handler that
    raises the termination flag.

    The 7 failures are one bug, not seven: a vault-relative path is a `PathBuf`, and its *string*
    form uses `\` on Windows. A ghost's label comes out `notes\Another Note.md`
    (`graph/index.rs`), a `folder:` scope compares a `/`-written prefix against that string
    (`graph/filter.rs`), `Vault::resolve_attachment` never matches a `/`-written query, and three
    `db::index` counts follow from the same thing. `vault::tests::names_a_vault_cannot_hold_are_refused`
    is a second and sharper bug: `create_note` refuses a name containing `/` but not one
    containing `\`, and on Windows `\` *is* a separator, so `back\slash.md` is accepted and writes
    into a subfolder.

    ### The separator rule
    A vault-relative path has **one text form: `/`-joined, on every platform**. It is not only a
    path. The same string is a graph node's label, a `folder:` filter's prefix, an index row's
    key, a backlink lookup and text the user reads in a status line — and every one of those is
    written by a human with `/`, in a note, in a config file, or in a query. A `PathBuf` renders
    with `\` on Windows, so letting the platform decide makes all five disagree with the note on
    disk. `vault::rel_text` is the one place that decides, and every site that turns a relative
    path into text goes through it: the link resolver's case-insensitive path table, the graph's
    ghost key and label, the folder scope's prefix match and its search, and the index's `path`
    column and its delete/rename keys. `glob.rs` already normalised the other direction (a typed
    link target's `\` to `/`), which is the tell that this was the intended invariant: the query
    side normalised and the stored side did not.

    The index's `path` column changes format with this. It is a cache the notes can rebuild, and
    no Windows build has ever written one, so there is nothing to migrate.

    The second bug is not a separator bug at all and is sharper: `FORBIDDEN_NAME_CHARS` already
    lists `\`, but `checked_rel` validates *components*, and on Windows `Path::components` treats
    `\` as a separator, so `back\slash.md` arrives as two clean components and is accepted —
    creating a folder instead of refusing. The rule now applies to the path's text before it is
    split, on every platform: a backslash in a name Shale is asked to create is refused whether
    the platform would have seen a separator or a filename character. On unix that name is
    perfectly legal on the filesystem, and Shale refuses it anyway, which is Obsidian's rule and
    the one that keeps a vault portable.

    Two follow-ups, not taken: the app still renders vault-relative paths with `display()` in
    status lines, MCP payloads and graph labels (`live.rs`, `graph/sim.rs`, `notes.rs`, `tabs.rs`,
    `open.rs`, `review.rs`), which is a wrong-looking path on Windows rather than a wrong answer;
    and `crates/core/src/graph/{index,filter}.rs` are the graph agent's files — four lines there,
    listed here so the ownership rule is honoured rather than quietly broken.

    Landed and re-run under Wine: **445 passed, 0 failed, 10 ignored** (was 437/7). The two tests
    the Linux count has and the Windows count does not are `atomic.rs`'s pair behind
    `#[cfg(unix)]`, so nothing is being skipped by accident. `target/winefix.sh` is the loop that
    gets a fresh prefix past the setupapi spin; it is scratch, and `cargo clean` takes it — the
    working prefix itself now lives at `~/.wine-shale`, outside the repo.

    ### Not built
    - **Live following** (reacting when the desktop flips dark↔light mid-session). The one-shot
      read at startup is what §15 asks for; `observe_window_appearance` exists and fires with
      gpui's placeholder value first, which is the same trap as above.
    - **Cursor shape per vim mode.** Spiked: gpui exposes only the *pointer* (`CursorStyle`,
      `Window::set_cursor_style`), no caret shapes, nothing to gate. The caret is already Shale's
      own quad in `line/mod.rs` (1.5 px bar in insert, block elsewhere), so per-mode shapes are
      one field (`LineElement::insert` → the mode) and two paint sites. Left unbuilt because it
      wants a look decided rather than guessed.

    ### Numbers
    `cargo test -p shale-app` **395 passed / 4 ignored** (was 390), peak RSS **95.1 MB** (was
    94.0 — the two new deps add no code, so this is the extra tests). Core **446** (was 442),
    mcp **35**. Clippy still exactly the 7 pre-existing warnings; `cargo fmt --check` clean.

46. **`space` is the leader, and the file tree folds away** — user request (2026-11-03), from
    `todo.md`. "Hide/show file tree with `space-e` in parity with neovim/other expanded vim
    tools. The editor should then expand to fill the empty space. This probably has some overlap
    with the planned focus mode." and "just remove `space` moving the cursor in insert mode, I
    never use it and that's what neovim does. It can just be for binds."

    ### What landed
    - **`space` moves nothing** (`e9b2bfa`). It was vim's right motion, so a leader chord jumped
      the cursor one column to the right before the second key arrived. Removed from the motion
      table, from the table-cell step, and from visual selection extension. `f<space>`,
      `t<space>` and `d<space>` still work — different tables, and the user reads those as find
      and delete, not as the leader. Read as *normal* mode: there is no space motion in insert
      mode, and taking `space` away there would break typing, which is the one thing the request
      cannot mean.
    - **`space e` folds the file tree away and brings it back** (`tree.toggle`, `TreeToggle`,
      `Outcome::ToggleTree`, `Workspace::set_tree_visible`). nvim-tree and NERDTree both answer
      `<leader>e` this way. Three doors, one action: the chord, `:tree [on|off]`, and the palette
      row. `set_tree_visible` is the single place the flag moves, so they cannot drift.
    - **The note takes the width for free.** The frame is `flex`, the sidebar is `flex_none`, and
      hiding the tree means not rendering it at all — so the note's `flex_1` column simply grows.
      No second layout path, and nothing to reconcile with focus mode (`space d`), which dims
      rather than moves. The overlap the user flagged is real but small: both are "get the chrome
      out of the way", neither changes the other, and they were left separate on purpose.
    - **Session**: `Session::tree_visible: Option<bool>`, `None` meaning showing, so a session
      file written before the toggle restores a window with its tree.

    ### The finding worth keeping: gpui holds a keystroke pending, not just on a miss
    `key_dispatch.rs::dispatch_key` returns *pending* before it returns bindings, so a context
    that binds both `space` and `space e` never fires the `space` binding at all — it waits out
    `PENDING_INPUT_TIMEOUT` (1 s) and replays it. The first version of this bound `space e` in
    the tree context alongside the existing `space => TreeOpen`, and a lone `space` on a row went
    from instant to a second late. The fix was to drop `space => TreeOpen` (`enter` opens a row)
    rather than to give the leader back: a key that fires a second late reads as a key that did
    not work. Worth knowing before adding any multi-stroke binding to a context that already
    binds its first key — which is why `ctrl-w h` lives in the *global* context, where `ctrl-w`
    is bound to nothing.

    ### The finding worth keeping: a painted bound is device pixels
    The width test asserted the note gains 260 px and failed with `3320 -> 3840`: the sidebar is
    `px(260.)` in *logical* points and `PaintQuad::bounds` is in *device* pixels, so the test
    window is at 2× and the column is 520. The assertion that holds at any scale is the
    relational one — the note's `x` goes to 0 and its width grows by exactly the `x` that went
    away — and it says more than the constant did anyway. Also: `PaintQuad::background` is a
    `Background`, not an `Option<Hsla>`; its fields are `pub(crate)`, and `as_solid()` is the door.

    ### Keyboard notes
    Leader letters taken: `f s r l p y d g e`. In the tree context `space` is now the leader
    prefix only (`space e`); `enter` opens a row. `e` was free in the tree, so nothing else moved.

    ### Numbers
    `cargo test -p shale-app` **402 passed / 4 ignored** (was 397), core **448 / 10 ignored**,
    mcp **35**. Clippy still exactly 7 — though the two in `core/src/graph/quadtree.rs` are now
    `unused variable: pinned` and `this if statement can be collapsed` rather than the pair of
    `Hsla` conversions recorded above, which is that file moving under the graph agent.
    `cargo fmt --all -- --check` clean.

    ### The live app's memory floor, measured. Every RSS figure in this file is a *test binary*;
    nobody had measured the app itself. A debug build opened on a copy of the demo vault for five
    seconds peaks at **238–242 MB**, and the same measurement at `e9b2bfa` (before the tree
    toggle) is **240–241 MB** — the same within run-to-run noise, so the toggle costs nothing.
    That number is over the 200 MB line the project rules say to look at, and it is worth looking
    at, but it is the app's floor and not something this change added. It is written down so the
    next person does not spend an afternoon blaming whatever they just built.

47. **Where the app's memory actually goes** — user request (2026-11-03). "let's do some testing
    and memory optimization. See if you can knock off some quick low hanging fruit."

    ### The decomposition, and the number that was wrong
    Peak RSS (`/usr/bin/time -v`, and `VmHWM`) charges a process the **whole** of every shared
    mapping it touches. For a GPU app that is the wrong question: the display driver's library
    pages are shared with every other client of the X server. `Pss` is the honest figure, and
    `smaps_rollup`'s `Anonymous` is the only part Shale can shrink. Release build, demo vault:

    | | kB |
    | --- | --- |
    | peak RSS (VmHWM) | 198,400 |
    | Rss | 183,000 |
    | Pss | 172,200 |
    | **Anonymous (the app's own)** | **40,600** |

    So ~150 MB of the "240 MB editor" is **other people's code**: `libnvidia-gpucomp` 28–43 MB,
    `libLLVM` 24.7, `/dev/nvidiactl` 15.1, `libnvidia-glcore` 13.2, `libnvidia-rtcore` 10.9,
    `libnvidia-eglcore` 9.7. Shale does not decide any of that. The app's own footprint is ~40 MB
    of heap plus ~24 MB of its own touched `.text`.

    ### Measured and rejected
    - **`MALLOC_ARENA_MAX=1`: 0.8 MB.** The first probe showed a 15 MB win; it was noise. Three
      alternating runs put it under a megabyte. This is the trap with single-run memory
      measurements on a GPU box — the NVIDIA mappings move by tens of megabytes between runs
      depending on how much of the shader compiler got touched, so *any* A/B has to alternate.
      `target/memab.py` does; `target/memprobe.py` is the per-run breakdown.
    - **The vault's own data is cheap.** Empty vault 192 MB, demo (3 notes) 198 MB, 5,000 notes
      209–212 MB: about **2.5 kB per note**, and a synthetic 2,000-note vault is indistinguishable
      from the 3-note one. Nothing to win here.
    - **The graph paint cache is bounded**: `cache.rs` holds exactly one `Batch`, replaced on every
      store, and `worth_keeping` refuses to store the first paint for a key. No leak.

    ### The one thing that moved, and what it is really worth
    There was no `[profile]` section at all, so release was cargo's default: 16 codegen units per
    crate, no cross-crate inlining. `lto = "thin"` + `codegen-units = 1`:

    | | before | after |
    | --- | --- | --- |
    | binary | 50.4 MB | 39.4 MB |
    | `.text` | 26.98 MB | 24.71 MB |
    | peak RSS | 198.4 MB | 198.8 MB |

    **It is a build and disk win, not a memory win.** The binary is 22% smaller and `.text` 8%
    smaller, but the resident set did not move at all — the pages that get touched are the ones
    the startup path executes, and inlining does not change which those are. Kept for the size
    and the startup fault count, and recorded as *not* a memory lever so nobody re-tries it
    expecting one.

    ### The lever that works but is not ours to pull
    Restricting the Vulkan loader to the one ICD this machine has a GPU for —
    `VK_DRIVER_FILES=/usr/share/vulkan/icd.d/nvidia_icd.x86_64.json` — is a **repeatable 8 MB**:
    198.5 → 190.1 MB peak, 174.8 → 166.6 Pss, both runs. wgpu 30 calls `enumerate_adapters`
    with `Backends::all()` (in gpui, not here), which makes the loader dlopen every ICD in
    `/usr/share/vulkan/icd.d` — on this box that is radeon, llvmpipe, dzn and their gallium,
    ~11 MB of code loaded to answer "not this GPU". wgpu 30 no longer honours a backend env var,
    so the only door is the loader's, and hardcoding an ICD path into the app would break every
    machine that is not this one. Worth a config key someday; not worth a silent default.

    ### Where the real growth is
    The graph tab, not the vault: 5k vault **209 MB** with a note open, **226 MB** with the graph
    tab restored; organic-5k **212 MB** → **239 MB**. Seventeen to twenty-seven megabytes for one
    tab. The suspects are the graph index (`note_links`, `by_path`, `by_tag`, `by_ghost`) and the
    **two `LinkResolver`s** `graph/index.rs` builds per index pass — each is four `HashMap`s
    holding a cloned `VaultEntry` per note, so every note's `PathBuf` is copied four times, twice
    over. `vault.rs` is ours; `core/src/graph/**` is the graph agent's.

    ### The resolver fix, and what it bought
    The graph agent was not running, and the user said to go ahead. `LinkResolver` now holds its
    entries **once** (`entries: Vec<VaultEntry>`) and every table maps to a `u32` index instead of
    a cloned `VaultEntry`. The public shape is unchanged — `new(&[VaultEntry])`, `resolve_link`
    and `resolve_attachment` still return `Option<&VaultEntry>` — so no caller moved, and
    `insert_shortest`'s shortest-path-wins tie-break is untouched (the existing stem-tie test in
    `vault::tests` covers it, and it still passes).

    | graph tab open | before | after | delta |
    | --- | --- | --- | --- |
    | 5k vault, peak RSS | 226.0 MB | **222.9 MB** | −3.1 |
    | 5k vault, anonymous | 67.4 MB | 64.7 MB | −2.7 |
    | organic-5k, peak RSS | 240.6 MB | **235.6 MB** | −5.0 |
    | organic-5k, anonymous | 82.1 MB | 78.7 MB | −3.4 |

    Two alternating runs each, same binary apart from this change. It also removes about 40,000
    `PathBuf` allocations per index pass on a 5k vault (four tables × five thousand entries × two
    resolvers), which should make the first `:graph` open faster — **not measured**; there is no
    index-build bench, only the paint bench.

    What is left in the graph tab's 17–27 MB, still unexamined: `note_links: HashMap<PathBuf,
    Vec<Link>>` plus `by_path` / `by_tag` / `by_ghost` in `core/src/graph/index.rs`, the sim's
    Barnes-Hut tree, and gpui's own scene arrays for ~18,500 link paths. The paint cache itself is
    bounded — one `Batch`, replaced on every store.

    ### Numbers
    Release build, demo vault, alternating runs: peak **198.4 MB**, Pss **172.2 MB**, anonymous
    **40.6 MB**. Debug build of the same: **240 MB**. Tests unchanged (no code changed): app 402,
    core 448, mcp 35, clippy 7, fmt clean.

## Parked threads (agreed 2026-10-28; not being worked now)

The user is pivoting, so these are written down rather than left in the
conversation. Roughly in order of what they have said they want.

1. ~~Vim-like note search with `/`~~ **Done 2026-10-28** (P0.5): the open buffer,
   not the vault (`ctrl-shift-f` stays vault search). `/` opens the field, typing
   lights up every match and moves the cursor to the first, `enter` closes the field
   and keeps the search, `n`/`N` walk it with wrap, `escape` abandons it. See the
   `/` search thread in Open threads for the matcher's rules, who owns the state,
   and what was left out.
2. ~~A scrolling popup panel~~ **Done 2026-10-28** (P0.4): the panel keeps a
   height it can show, scrolls to follow the keyboard, and flips above its line
   near the bottom of the window. See the shared scroll model bullet in Open
   threads — it is one model (`crates/app/src/list.rs`) for the panel and the
   picker, and `Popup::drawn()` is the single answer to "which rows are there",
   which is what keeps the render, the panel's height and the click corridor from
   drifting apart.
3. ~~A scrolling picker list~~ **Done 2026-10-28** (P0.4): `RANK_LIMIT` is 1000,
   so a big vault's quick-open is no longer truncated, and the list scrolls on the
   same model as the panel. `VISIBLE_ROWS` is still a fixed 12 rather than the
   window's height, and there is no mouse-wheel scrolling; both are recorded in
   the same Open threads bullet.
4. **`textDocument/hover` behind a capability check.** Harper 2.8 does not
   implement hover (`-32601`), so `K` answers from the notes we already hold.
   Ask a server that advertises `hoverProvider` in its `initialize` answer, and
   show what it says in the same panel.
5. **Grammar fixes applied live.** The popup can apply a spelling fix (tested),
   but a grammar `codeAction` has never been applied to a note the user is typing
   in. Same path, different server answer; the risk is the buffer moving under the
   cursor.
6. **`K` with a count** (`3K`), which the vim engine currently reads as three
   hovers' worth of nothing.
7. **Horizontal scrolling** for a table wider than the window, and for long
   unwrapped rows. Also the wide-glyph column widths, which the shaped-geometry
   display columns would settle along with j/k accuracy.
8. ~~Autosave~~ **Done 2026-10-28** (P0.2): a 2 s idle debounce, on blur, on the
   window-manager close, and the existing write-before-quit. See the autosave
   thread in Open threads — including the gpui hook that covers the close, which
   this project first believed did not exist. `:w` is still a real save, which is
   the one part of the user's assumption this did *not* give them.
9. ~~Persisting a live theme switch~~ **Done 2026-10-28** with (12): a theme the
   user chooses is spliced into `<vault>/.shale/config.toml` at once. See the
   config thread in Open threads.
12. ~~Config and vault metadata in `<vault>/.shale/`~~ **Done 2026-10-28** — the
    config moved, the starter is generated, and the writer is a splice (see the
    config thread in Open threads). What is left of this thread is the rest of the
    directory's future tenants: the database and any cache, which P1 puts in
    `.shale/` too. `Vault::guard_unprotected` already refuses to let a rename or
    delete touch a dot directory, so `.shale` is safe from the file tree.
10. ~~Module splits~~ **Done 2026-10-28** (P0.3): `vim.rs`, `buffer.rs` and
    `theme/mod.rs` are directories now (see the module-sizes thread in Open
    threads). Nothing is over the rule; `line.rs` (971) and `workspace/mod.rs`
    (970) are the two sitting on it, and `line.rs` would split as the element
    (`line/mod.rs`) and the run builder plus style map (`line/runs.rs`).
11. **The `bench/` work the user drafted** in `d606dfc`. `ydotool` is allowed only
    there.
12. **The review strip was the one view left out of the theme fan-out** (found by the
    user, 2026-11-03). `Review` caches an `Rc<Palette>` like the editor, the picker and
    the graph, and `Workspace::apply_palette` handed the new one to the window, every
    tab and the open picker — but not to `self.review`. Any theme applied after the
    workspace was built (`:theme`, a picker preview, the desktop-follow watcher for a
    vault that names no theme) left the strip painting the startup palette. Fixed, and
    pinned by a paint test that switches to `gruvbox-dark` and re-reads the strip's own
    rule; reverting the fix makes it fail, which is how it was checked. **The general
    lesson is the one to keep:** a new view that caches its palette has to be added to
    `apply_palette`, and nothing in the type system says so. Two more strip fixes came
    out of the same report: it was mounted *after* the status bar, so it painted below
    the bar its own module doc says it sits above; and it had no focus signal at all,
    which matters because `y` accepts a hunk in one state and yanks a character in the
    other — its rule is now `accent` while it holds the keyboard (§5 amended).
    **Verified by the user, 2026-11-03:** the band they saw was close to `#dfe3ec`, which
    is the **Light** palette's `popup_bg` — so this was the stale-palette bug and nothing
    else. The 5k demo vault was the window, and it names `theme = "dark"`, whose own
    `popup_bg` is `#303036`; a light-looking strip in a dark-named vault is exactly what a
    palette applied after construction leaves behind. (The alternative reading — that §5's
    elevation simply looked light against the near-black note and status bar — was wrong,
    and is left here because the two are easy to confuse and the hexes are what separate
    them.)
13. **`scripts/review_proposal.py` — the way to get the review strip on screen without
    rebuilding the setup by hand** (added 2026-11-03). It asks the running window which
    note is open (`live_note`), writes a `[mcp.profile."review-strip"]` scoped to exactly
    that one note with `review = true`, appends one sentence through `write_note`, and
    prints the id plus the `--retract` line. The profile block sits between sentinel
    comments and is rewritten in place, so it follows the note from run to run and never
    widens to a wildcard; `--clean` deletes it. **The reason it is scoped to one note:** a
    scratch profile that could write the whole vault would make the test harness the thing
    that bypasses the review path. It also re-checks the note on disk afterwards and fails
    loudly if the sentence landed in the file, because a harness that quietly *can* write
    is worse than no harness.
14. **Callout marks (§8's drawn-glyph exception, first one landed)** — 2026-11-03.
    `crates/app/src/line/marks.rs` holds the shape table and the painting; the header row
    is identified by `Style::CalloutTitle` (`RowStyle::callout_head`), and the mark is
    drawn once per box in the gutter, not on every row. **The finding worth keeping:**
    the palette gives fourteen callout kinds ten colours, and four pairs share one
    outright — with live preview hiding `[!type]`, those pairs are unreadable today, so
    the mark is a second channel and not decoration. The invariant (kinds sharing a colour
    never share a mark, checked against both built-ins) is a test, and it was confirmed to
    fail when two kinds were given the same shape. **They did not render at first, and the
    reason is the gotcha now at the top of the GPUI list:** `overflow_scroll` clips to the
    scroller's own bounds minus borders, and the note's `px_4()` lived on the workspace's
    column, so the marks were painted outside the mask — silently, with no test failure.
    The note's gutter is now `style::GUTTER`, applied as `editor-scroll`'s left padding, and
    it is a **named shared column** rather than padding sized to one glyph: fold markers,
    line numbers, a changed-line rule and provenance marks all want it, and the mark's
    position is derived from `GUTTER`/`MARK_GUT` so layout and painting cannot drift.
    **Still not verified visually:** a headless screenshot was attempted and failed — shale
    runs under Xvfb but gpui creates no X window there, so `scripts/screenshot.py` finds
    nothing. The paint test proves every kind reaches gpui's painter without a tessellation
    failure (which would draw *nothing at all*, hence the `debug_assert` in `marks::paint`),
    but it cannot say the glyph looks right.
    **Done since:** `CalloutKind::Other` takes `callout_note` as its doc always claimed (it
    had been wearing `link`'s blue, so an unknown type read as `info`), and `contrast::audit`
    now judges every callout accent against both the box and the note, walked from
    `callout_accent` so a new kind is audited automatically. An existing test pinned the old
    `Other => accent` behaviour and had to be corrected, not just extended.
15. **The fold marker moved into the gutter** — 2026-11-03. A folded heading now carries
    `style::GLYPH_COLLAPSED` (`▸`, the file tree's own disclosure glyph) in the gutter and
    the hidden count inline after its text; the `⋯` that used to lead the label is gone,
    because the affordance and the information want different places — the gutter is 16 px
    and "2 more lines" is not. `FoldMarker` holds `ranges: Vec<(Pixels, Pixels)>` rather
    than one `x`, measured from the line's left edge, so the gutter's range is
    **negative** and `editor/input.rs` asks whether the click is inside *any* range. A
    `Vec` and not two named fields on purpose: the gutter is a shared column and "one
    click range per thing drawn in it" is the shape that grows. `line::marks::glyph_x` is
    now the single place a gutter mark is positioned from, path or glyph — `mark_box` calls
    it, so the callout mark and the fold glyph cannot drift apart.
    **The finding worth keeping:** a shaped gutter mark has to pick a font size, and the
    row's size is wrong. Folds live on headings, a level-one heading is 22 px, and `▸` at
    22 px shapes 13.2 px wide — wider than `GUTTER` minus `MARK_GUT`, so gpui cropped it at
    the column's left edge with no error and no failing test. The paint test that asserts
    the range stays inside the column caught it on the first run. `style::GUTTER_GLYPH_SIZE`
    (the body size) is what every shaped mark in the column is drawn at, capped by the row's
    size so a note set below the body size still has a mark that fits its line
    (`LineElement::gutter_glyph_size`); path marks were already fixed-size, so the rule was
    always there, just unstated.
    **Tests:** `tests::paint::a_fold_is_clickable_in_the_gutter` (both ranges, the gutter
    one inside the column, and a click left of the line's content edge still toggling the
    fold — hit lines are chosen by y, so a gutter click resolves to the row with a negative
    `local_x`) and `line::tests::a_gutter_mark_of_any_width_stays_inside_the_gutter`.
    App 413 passed / 4 ignored, core 449 / 10, mcp 35, clippy still exactly the 7. One new
    `#[allow(dead_code)]` on `FoldMarker::line`, which only the paint tests read now that
    the click test uses ranges.
