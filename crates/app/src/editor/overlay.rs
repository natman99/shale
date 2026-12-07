//! The inline half of agent edit review (roadmap P2.5b): a queued proposal painted in
//! the note where accepting it would land it.
//!
//! **The strip stays authoritative; the note is opportunistic.** Every decision — what
//! is queued, whose profile proposed it, whether it has been accepted — lives in
//! `crate::review` and the files under `.shale/pending-edits/`. What lives here is one
//! question: given *this* buffer's text, where would each hunk sit, and what would it
//! take away. A hunk that no longer fits the note has no placement at all, so it is not
//! painted; the strip still lists it, badged stale, and the note says nothing. An
//! overlay that showed a change the accept would refuse would be worse than no overlay.
//!
//! **Removals are not phantom.** The lines a proposal would take away are lines the
//! buffer already holds, so the overlay strikes the note's own text and puts a bar
//! beside it. Only the *additions* are phantom rows: they are not in the buffer, and
//! nothing that moves through the note — `j`/`k`, selection, search, folds, the ruler —
//! sees them. They hang off the display line they belong after, which is what keeps the
//! buffer's display model (and every motion computed from it) exactly as it was.
//!
//! **Placement is the editor's job, not the window's.** The buffer moves with every
//! keystroke, so a placement worked out when the queue changed is pointing at the wrong
//! lines the moment the user types. The window pushes the hunks; the editor re-places
//! them against its own text whenever it paints or is asked a key question.

use std::collections::HashMap;
use std::rc::Rc;

use gpui::{Context, IntoElement, LineWrapperHandle, Pixels, SharedString, Styled, px};
use gpui::{InteractiveElement, ParentElement};
use shale_core::diff::{self, Hunk};
use shale_core::transclude::{Body, EmbedLine, EmbedRow, Origin, Sources};
#[cfg(test)]
use shale_core::vault::rel_text;
use shale_core::vim::Mode;

use crate::line::DisplayLine;
use crate::line::marks::{self, GutterMark};
use crate::line::phantom::{INDENT_STEP, PhantomKind, PhantomLine};
use crate::theme;

use super::{MarkdownEditor, View, embeds};
use crate::line::LineElement;

/// One queued proposal, as the editor needs it in order to paint it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct InlineEdit {
    /// The queue's id for the proposal — the file stem, the same name the strip and the
    /// MCP tools use — which is what the collapse state is keyed by.
    pub(crate) id: SharedString,
    /// The hunks, in note order, exactly as the queue file holds them.
    pub(crate) hunks: Vec<Hunk>,
    /// Which hunk the review strip's marker is on, if any, so the note and the strip
    /// point at the same change rather than at two nearby ones.
    pub(crate) current: Option<usize>,
}

/// One hunk placed against this editor's text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Placed {
    /// Which [`InlineEdit`] this came from, and which hunk of it.
    pub(crate) edit: usize,
    pub(crate) hunk: usize,
    /// The proposal's id, carried so a caller can name the hunk without the list it
    /// came out of.
    pub(crate) id: SharedString,
    /// The buffer rows the proposal would take away. These are real rows: the overlay
    /// strikes them rather than drawing a copy.
    pub(crate) removed: Vec<usize>,
    /// The lines it brings, each group anchored **before** the given buffer row (a
    /// number past the last row means "at the end"). These are the phantom rows.
    pub(crate) added: Vec<(usize, Vec<String>)>,
    /// The hunk the strip's marker is on.
    pub(crate) current: bool,
    /// Whether its additions are collapsed to a count (`za` on one of its lines).
    pub(crate) collapsed: bool,
}

impl Placed {
    /// `−N +M`, the count a collapsed hunk shows.
    pub(crate) fn counts(&self) -> (usize, usize) {
        (
            self.removed.len(),
            self.added.iter().map(|(_, lines)| lines.len()).sum(),
        )
    }
}

impl MarkdownEditor {
    /// Hand the editor the proposals that concern the note it is holding.
    ///
    /// The window filters by note; the editor does not know what file it is showing, and
    /// does not need to. Repainting only when something actually changed keeps a queue
    /// beat from waking every window's note every second.
    pub(crate) fn set_pending_edits(&mut self, edits: Vec<InlineEdit>, cx: &mut Context<Self>) {
        if edits == self.pending_edits {
            return;
        }
        self.pending_edits = edits;
        cx.notify();
    }

    /// Place every hunk against the current text. A hunk that does not fit — the same
    /// stale verdict [`diff::apply`] reaches — is simply absent, which is what keeps the
    /// overlay from painting a change the accept would refuse.
    ///
    /// Preview mode has no caret and is a reading view, and raw mode is deliberately the
    /// file as it sits on disk; a proposal is neither, so the overlay is off in both.
    pub(crate) fn placed(&self) -> Vec<Placed> {
        if self.view != View::Live {
            return Vec::new();
        }
        // The `Ref` is held for the whole placement pass: `text` is a slice of the
        // buffer, so the borrow has to outlive it. Nothing in here edits the buffer.
        let buf = self.note.buffer.borrow();
        let text = buf.text();
        let mut out = Vec::new();
        for (edit, proposal) in self.pending_edits.iter().enumerate() {
            for (hunk, h) in proposal.hunks.iter().enumerate() {
                let Some(at) = diff::place(text, h) else {
                    continue;
                };
                out.push(Placed {
                    edit,
                    hunk,
                    id: proposal.id.clone(),
                    removed: at.removed,
                    added: at.added,
                    current: proposal.current == Some(hunk),
                    collapsed: self.collapsed_inline.contains(&(proposal.id.clone(), hunk)),
                });
            }
        }
        out
    }

    /// The rows whose bare `y`/`x`/`za` belong to a proposal rather than to vim.
    ///
    /// A phantom row has no buffer row to stand on, so "the cursor is inside a phantom
    /// region" is answered as the rows around it: the struck rows the proposal would
    /// take away, and for a hunk that only adds, the row it would add above. That is the
    /// line the caret is on when the user is looking at an insertion, which is what makes
    /// `y` mean the same thing there as it does on a struck line.
    pub(crate) fn review_lines(&self) -> Vec<(usize, usize)> {
        if self.view != View::Live {
            return Vec::new();
        }
        let last = self.note.buffer.borrow().line_count().saturating_sub(1);
        let mut rows: Vec<usize> = Vec::new();
        for placed in self.placed() {
            rows.extend(placed.removed.iter().copied());
            for (anchor, _) in &placed.added {
                // Anchored before `anchor`; the caret for that spot is on `anchor` when
                // there is such a row, and on the row above when the addition is at the
                // end of the note.
                rows.push(if *anchor <= last { *anchor } else { last });
            }
        }
        rows.sort_unstable();
        rows.dedup();
        // Merged into spans because the engine asks "is the cursor on one of these", and
        // a two-element range per row would make that a walk of the whole list.
        let mut lines: Vec<(usize, usize)> = Vec::new();
        for row in rows {
            match lines.last_mut() {
                Some(last) if last.1 + 1 == row => last.1 = row,
                _ => lines.push((row, row)),
            }
        }
        lines
    }

    /// The overlay as this editor would paint it: one line per struck row and per
    /// phantom row, in the order the note draws them. For the tests, which should read
    /// the shape of an overlay rather than squint at pixels.
    #[cfg(test)]
    pub(crate) fn overlay_shape(&self) -> Vec<String> {
        let mut out = Vec::new();
        for placed in self.placed() {
            let (removed, added) = placed.counts();
            out.push(format!(
                "hunk {}: −{removed} +{added}{}{}",
                placed.hunk,
                if placed.collapsed { " [collapsed]" } else { "" },
                if placed.current { " [marked]" } else { "" },
            ));
            for row in &placed.removed {
                out.push(format!("  strike row {row}"));
            }
            // A collapsed hunk paints its count instead of its lines, which is what
            // [`MarkdownEditor::frame`] does with the same flag.
            if placed.collapsed {
                continue;
            }
            for (anchor, lines) in &placed.added {
                if lines.is_empty() {
                    continue;
                }
                out.push(format!("  before row {anchor}"));
                for line in lines {
                    out.push(format!("    + {line}"));
                }
            }
        }
        out
    }

    /// What the transclusions would paint, for the tests: the row that asks, then the
    /// body it brings, indented by how deep each row sits, a stopped embed in brackets.
    #[cfg(test)]
    pub(crate) fn embed_shape(&mut self) -> Vec<String> {
        let Some(vault) = self.vault.clone() else {
            return Vec::new();
        };
        if self.view == View::Raw {
            return Vec::new();
        }
        let mut out = Vec::new();
        // Resolved before the loop, as the frame does: the body of the loop asks this
        // view about answers, and a borrow of its buffer held across that would lock
        // the body out.
        let bodies = {
            let sources = embeds::OpenFirst {
                notes: &self.notes,
                vault: &vault,
            };
            self.embeds
                .resolve(self.note.buffer.borrow().text(), &sources)
        };
        for (row, body) in bodies {
            match body {
                Body::Nothing => {}
                Body::Query(query) => {
                    // The block the frame would paint, read rather than re-derived: a
                    // describe that computed its own badge could disagree with the frame
                    // and still pass.
                    let block = self.query_block(&query, &vault);
                    out.push(format!(
                        "embed row {row}: query {}",
                        block.badge.unwrap_or_default()
                    ));
                    for line in block.lines {
                        out.push(format!("    + {}", line.text));
                    }
                }
                Body::Badge(badge) => out.push(format!("embed row {row}: badge {}", badge.label)),
                Body::Lines(lines) => {
                    out.push(format!("embed row {row}"));
                    // The gutter is part of the shape a test can pin. A dot that is not
                    // in the frame cannot be asserted on; a dot in the frame but not on
                    // screen is a different bug, and the paint tests' problem.
                    let gutter = self.embed_gutter(
                        &lines
                            .iter()
                            .map(|line| line.origin.clone())
                            .collect::<Vec<_>>(),
                    );
                    for (EmbedLine { depth, origin, row }, row_gutter) in
                        lines.into_iter().zip(gutter)
                    {
                        let text = match row {
                            EmbedRow::Text(text) => text,
                            // Brackets because a stopped embed is a name, not a line.
                            EmbedRow::Badge(badge) => format!("[{}]", badge.label),
                        };
                        // The address is part of the shape a test can pin: a painted
                        // row that does not know which note and row it came from
                        // cannot be clicked, caret-ed into, or checked for existing.
                        let at = origin
                            .map(|o| format!("@{}:{}", rel_text(&o.path), o.row))
                            .unwrap_or_default();
                        let dot = if row_gutter.iter().any(|mark| {
                            matches!(
                                mark,
                                GutterMark::Glyph {
                                    mark: marks::Mark::Dot,
                                    ..
                                }
                            )
                        }) {
                            crate::style::GLYPH_DIRTY
                        } else {
                            ""
                        };
                        out.push(if at.is_empty() {
                            format!("{}{dot}{text}", "  ".repeat(depth))
                        } else {
                            format!("{}{dot}{at} {text}", "  ".repeat(depth))
                        });
                    }
                }
            }
        }
        out
    }

    /// The proposal the cursor is standing on, if any — which is what decides whether
    /// `za` collapses a proposal or folds a section, and which hunk the strip's `y`/`x`
    /// should act on when the note has the keyboard.
    pub(crate) fn hunk_at_cursor(&self) -> Option<Placed> {
        let (row, _) = self
            .note
            .buffer
            .borrow()
            .row_col(self.note.buffer.borrow().cursor());
        self.placed()
            .into_iter()
            .find(|placed| self.covers(placed, row))
    }

    /// Whether a placed hunk speaks for buffer row `row`.
    fn covers(&self, placed: &Placed, row: usize) -> bool {
        if placed.removed.contains(&row) {
            return true;
        }
        let last = self.note.buffer.borrow().line_count().saturating_sub(1);
        placed.added.iter().any(|(anchor, _)| {
            let anchor_row = if *anchor <= last { *anchor } else { last };
            anchor_row == row
        })
    }

    /// Collapse a proposal's additions to a count, or bring them back (`za` on one of
    /// its lines). Returns whether the hunk is collapsed afterwards.
    ///
    /// This is the overlay's own collapse, keyed by proposal and hunk. The strip's `za`
    /// collapses a *proposal* to one row in the list; these are different widgets
    /// collapsing different things, and sharing the state would make one key do two
    /// things at once.
    pub(crate) fn toggle_inline_collapse(&mut self, id: &str, hunk: usize) -> bool {
        let key = (SharedString::from(id.to_string()), hunk);
        if !self.collapsed_inline.remove(&key) {
            self.collapsed_inline.insert(key);
            true
        } else {
            false
        }
    }
}

/// One phantom block: the lines one hunk would add, or the count it shows when the user
/// collapsed it — or the body of a `![[transclusion]]`, which hangs off the row that
/// asks for it the same way (roadmap P4.0a).
///
/// The two share a type because the geometry is the same in both cases: rows that are
/// not in the buffer, painted beside a host row, invisible to everything that moves
/// through the note. What differs is where the text came from and how it is dressed.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Block {
    /// The lines to paint. Empty when the block is collapsed or is a bare badge.
    pub(crate) lines: Vec<BlockLine>,
    /// Set when collapsed: the `−N +M` that stands in for the lines.
    pub(crate) badge: Option<String>,
    /// The link a badge row stands for, when the badge is an embed's. This is what turns
    /// the caption into a door: a click on the badge does what `gd` on the `![[…]]` row
    /// does (roadmap P4.0a, leftover #1). A proposal's collapsed `−N +M` badge names no
    /// link, so it has none.
    pub(crate) door: Option<shale_core::transclude::EmbedRef>,
    /// The hunk the strip's marker is on, which paints a wider bar.
    pub(crate) current: bool,
    pub(crate) kind: BlockKind,
    /// The block this view is *editing* (roadmap P4.0b): its rows are painted as
    /// ordinary line elements over the embedded note's buffer, so they carry a caret,
    /// a selection and a click target. Every other embed block is a picture.
    pub(crate) entered: bool,
    /// The embedded note's closed folds, as this view holds them — only for the block
    /// being edited, because that is the only block with a view state of its own
    /// (ruling 16: `za` inside a block folds the embedded note, in that view). The
    /// rows it lists are dropped from the block, and the counts are what the open
    /// heading paints as its marker.
    pub(crate) fold: Option<shale_core::fold::FoldView>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BlockKind {
    /// A queued proposal's additions: the palette's green, no markdown styling (proposed
    /// text is a change being offered, not the note's prose), no indent.
    Proposal,
    /// Another note's lines: the note's own colours and markdown, stepped right by depth.
    Embed,
    /// A query note's answer: its own header, its rows, its refusal. Not markdown —
    /// the table is what the program computed, and its cells are data, not prose.
    Query,
}

/// One row of a phantom block.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct BlockLine {
    pub(crate) text: String,
    /// How many embeds deep this row is: 0 for a proposal's rows, 1 for the body of the
    /// host's own `![[…]]`, deeper for an embed inside that.
    pub(crate) depth: usize,
    /// A row that names an embed rather than carrying its content — an embed past the
    /// depth cap, or one already on the chain. It wears the link colour, because the
    /// name is the thing the reader can act on.
    pub(crate) badge: bool,
    /// The link a badge row stands for, so the row can be clicked open. `None` for every
    /// other row, which is addressed by `origin` instead.
    pub(crate) door: Option<shale_core::transclude::EmbedRef>,
    /// Spans over `text` for a row that carries its own styling rather than markdown's:
    /// a query table colours the cell that names a note the way a link is coloured,
    /// because that cell is the thing the reader can act on. Empty for every other row.
    pub(crate) spans: Vec<(usize, usize, shale_core::mdstyle::Style)>,
    /// This row's own paint kind, when the block's kind does not say it: one query
    /// block holds a header, answer rows and a refusal, and those are three different
    /// things wearing one bar.
    pub(crate) phantom: Option<crate::line::phantom::PhantomKind>,
    /// A grid to draw behind this row: the query note's answer, wearing the column edges
    /// and shaded header a table typed into the note gets. `None` for every other block
    /// row — an embedded note's rows and a proposal's are text, not cells.
    pub(crate) grid: Option<crate::table_view::GridPaint>,
    /// The character-cell range of the cell a door sits in, from the grid's left edge, so
    /// the click that follows the link has to land on the cell rather than anywhere along
    /// the row. `None` for a row with no grid, whose band is the block's whole width.
    pub(crate) door_span: Option<(usize, usize)>,
    /// Which note this row is a line *of*, and which row of it. `None` for a
    /// proposal's rows (they belong to no note until they are accepted) and for a
    /// badge. This is what makes the painted row addressable: a click on it, a
    /// caret in it, and the check for "is this section still there" all start here
    /// (roadmap P4.0b).
    pub(crate) origin: Option<Origin>,
    /// What this row hangs in the gutter, decided by the frame and carried to whichever
    /// element paints the row — a picture or a line element, since one embedded note's
    /// rows can be either inside the same block. Today: the dot for a note ahead of its
    /// file.
    pub(crate) gutter: Vec<GutterMark>,
}

/// Where the overlay's pieces go in one frame.
pub(crate) struct Frame {
    /// Buffer row -> whether the strip's marker is on the hunk that would take it away.
    /// Every row here is painted struck through, in the palette's red, with a bar down
    /// its left edge.
    pub(crate) struck: HashMap<usize, bool>,
    /// Display-line index -> the blocks hanging **after** that line.
    pub(crate) after: HashMap<usize, Vec<Block>>,
    /// Display-line index -> the blocks hanging **before** that line, which is what an
    /// addition at the very top of a note needs.
    pub(crate) before: HashMap<usize, Vec<Block>>,
}

impl MarkdownEditor {
    /// Lay the placed hunks out over this frame's display lines.
    ///
    /// A block anchored before row `A` hangs after the last **visible** row above `A`,
    /// which is what keeps it in the right place when the rows around it are folded away
    /// or hidden by live preview. With nothing visible above it — an addition at the top
    /// of the note — it hangs before the first visible line instead.
    pub(crate) fn frame(&mut self, display: &[DisplayLine]) -> Frame {
        let mut frame = Frame {
            struck: HashMap::new(),
            after: HashMap::new(),
            before: HashMap::new(),
        };
        // The rows this frame actually draws, and their first and last display lines.
        let mut visible: Vec<usize> = Vec::new();
        let mut first_of: HashMap<usize, usize> = HashMap::new();
        let mut last_of: HashMap<usize, usize> = HashMap::new();
        for (index, line) in display.iter().enumerate() {
            match first_of.entry(line.row) {
                std::collections::hash_map::Entry::Vacant(entry) => {
                    entry.insert(index);
                    visible.push(line.row);
                }
                std::collections::hash_map::Entry::Occupied(_) => {}
            }
            last_of.insert(line.row, index);
        }
        for placed in self.placed() {
            for row in &placed.removed {
                frame.struck.insert(*row, placed.current);
            }
            let (removed, added) = placed.counts();
            for (anchor, lines) in placed.added {
                let block = Block {
                    entered: false,
                    fold: None,
                    // A collapsed hunk trades its lines for a count, which is what lets
                    // a twelve-line proposal be skimmed without twelve rows of green.
                    badge: placed.collapsed.then(|| format!("−{removed} +{added}")),
                    // A count names no link: there is nothing to open from it.
                    door: None,
                    lines: if placed.collapsed {
                        Vec::new()
                    } else {
                        lines
                            .into_iter()
                            .map(|text| BlockLine {
                                door_span: None,
                                text,
                                depth: 0,
                                badge: false,
                                door: None,
                                spans: Vec::new(),
                                phantom: None,
                                grid: None,
                                // A proposed row belongs to no note until the
                                // proposal is accepted, so it has no address.
                                origin: None,
                                // ...and nothing to hang in the gutter beyond the
                                // proposal's own rule.
                                gutter: Vec::new(),
                            })
                            .collect()
                    },
                    current: placed.current,
                    kind: BlockKind::Proposal,
                };
                // The last visible row above the anchor: `visible` is in buffer order, so
                // walking backwards finds it without scanning the whole note again.
                let host = visible.iter().rev().copied().find(|r| *r < anchor);
                match host {
                    Some(host) => frame.after.entry(last_of[&host]).or_default().push(block),
                    None => {
                        if let Some(row) = visible.first().copied() {
                            frame.before.entry(first_of[&row]).or_default().push(block);
                        }
                    }
                }
            }
        }
        self.embed_frame(display, &mut frame, &last_of);
        self.query_frame(display, &mut frame);
        frame
    }

    /// The query note's answer (roadmap P4.3 M3), hung under the last visible row of
    /// the program that computed it: the marker row when the fold is shut, the last
    /// line of the SQL when it is open. One rule, so the answer is always below
    /// whatever of the program is on screen — and never beside a row it is not about.
    fn query_frame(&mut self, display: &[DisplayLine], frame: &mut Frame) {
        // Raw mode is the source: it shows the program and computes nothing on screen.
        if self.view() == View::Raw || display.is_empty() {
            return;
        }
        let Some(answer) = self.query_answer() else {
            return;
        };
        let entries = self.embeds.entries().to_vec();
        let lines = super::query_view::answer_lines(&answer, &entries);
        if lines.is_empty() {
            return;
        }
        frame
            .after
            .entry(display.len() - 1)
            .or_default()
            .push(Block {
                lines,
                badge: None,
                door: None,
                current: false,
                kind: BlockKind::Query,
                entered: false,
                fold: None,
            });
    }

    /// The transclusions (roadmap P4.0a): a row that is nothing but `![[…]]` shows the
    /// body of what it points at **under itself**.
    ///
    /// The gutter marks for a body's rows: a dot on the first row of each note's run
    /// inside the block, when that note is ahead of its file (roadmap P4.0b).
    ///
    /// Per run and not per block, because a nested embed's rows are a *different* note's
    /// text — the outer block's top row is not where its unsaved words are. The host's
    /// tab dot is already transitive, so the tab says *that* something is unwritten; this
    /// says *which block on screen* it is in, which is the half a tab cannot tell you —
    /// and an embedded note with no tab of its own has nothing else to light.
    fn embed_gutter(&self, origins: &[Option<Origin>]) -> Vec<Vec<GutterMark>> {
        let mut shown: Option<std::path::PathBuf> = None;
        origins
            .iter()
            .map(|origin| match origin.as_ref() {
                Some(o) if shown.as_ref() != Some(&o.path) => {
                    shown = Some(o.path.clone());
                    if self.notes.get(&o.path).is_some_and(|note| note.dirty.get()) {
                        vec![GutterMark::Glyph {
                            mark: marks::Mark::Dot,
                            color: self.palette.accent,
                        }]
                    } else {
                        Vec::new()
                    }
                }
                // A badge row belongs to no note, and does not end the run of the note
                // whose rows surround it.
                _ => Vec::new(),
            })
            .collect()
    }

    /// The fold state this view holds for an embedded note, if it holds one.
    ///
    /// The block being edited answers from the slot the caret is using — that is where
    /// `za` writes while the caret is inside. A read-only block answers from the state
    /// kept aside when the caret last left it, so a fold made inside does not pop open
    /// again the moment the caret steps out. A note this view has never edited has no
    /// such state, because nothing in this view ever asked for a fold.
    fn embed_fold(
        &mut self,
        target: Option<&std::path::PathBuf>,
        entered: bool,
    ) -> Option<shale_core::fold::FoldView> {
        if entered {
            let note = self.entered.as_ref().map(|embed| embed.note.clone())?;
            let mut buffer = note.buffer.borrow_mut();
            return Some(buffer.fold_view(&mut self.slot));
        }
        let target = target?;
        let slot = self.embed_slots.get_mut(target)?;
        // A read-only block's note is usually not open anywhere: no tab shows it and the
        // caret is not inside it, so the registry let it go the moment the caret stepped
        // out. Ask the same source the resolver reads — the open buffer if there is one,
        // the file otherwise — and key the region cache on a hash of that text rather
        // than a buffer's change id: unchanged text keeps its cached regions, changed
        // text loses them, which is exactly what a change id means.
        let vault = Rc::clone(self.vault.as_ref()?);
        let notes = Rc::clone(&self.notes);
        let sources = embeds::OpenFirst {
            notes: &notes,
            vault: &vault,
        };
        let text = sources.text(target)?;
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        std::hash::Hash::hash(&text, &mut hasher);
        let change_id = std::hash::Hasher::finish(&hasher);
        // The same count `Buffer::line_count` gives, so the collapsed vector is the
        // length the block indexes it with.
        let line_count = text.matches('\n').count() + 1;
        Some(slot.fold_view(&text, change_id, line_count))
    }

    /// The host row stays on screen — it is the author's own text, editable, and the
    /// thing that says where the borrowed lines come from. The body hangs after it, which
    /// is the same anchor a proposal's additions use, so one insertion pass draws both.
    ///
    /// Raw mode shows none of it: raw mode is the file as it sits on disk, and an embed's
    /// body is not in this file.
    /// The block a query embed contributes (roadmap P4.3 M4): the badge sentence and the
    /// answer's rows, hung under the row that asked for them.
    ///
    /// One producer, because the frame paints this and the tests read it: a describe that
    /// re-derived the badge could pass while the frame said something else.
    ///
    /// The program is read through `OpenFirst`, the same door an embedded note's text
    /// comes through, so a `.shq` being edited in a tab answers with the program the
    /// reader is looking at; the answer itself is re-run only when that text or the index
    /// moves.
    fn query_block(
        &mut self,
        query: &shale_core::transclude::QueryBody,
        vault: &shale_core::vault::Vault,
    ) -> Block {
        let notes = std::rc::Rc::clone(&self.notes);
        let sources = embeds::OpenFirst {
            notes: &notes,
            vault,
        };
        let answer = self.query_answer_at(query, &sources);
        // A row naming a note is that note, by the host's list: the same rule the query
        // note's own table and the picker's rows use.
        let entries = self.embeds.entries().to_vec();
        Block {
            lines: super::query_view::answer_lines(&answer, &entries),
            // The badge is the marker row's answer shape (EDGE-10) — but the shape
            // alone. The host's own row above already names the query, so a name here
            // would be printed twice (the reader's first complaint, 2026-11-10).
            badge: Some(super::query_view::answer_count(&answer)),
            // The title row opens the file that computed the answer. It is a door
            // because the index files this embed as a link and the same list colours
            // it: the colour, the click and the row all mean the same thing (M4b).
            door: Some(query.embed.clone()),
            current: false,
            kind: BlockKind::Query,
            entered: false,
            fold: None,
        }
    }

    fn embed_frame(
        &mut self,
        _display: &[DisplayLine],
        frame: &mut Frame,
        last_of: &HashMap<usize, usize>,
    ) {
        let Some(vault) = self.vault.clone() else {
            return;
        };
        if self.view == View::Raw {
            return;
        }
        // The entered block's rows are painted from the embedded note's buffer, so the
        // links coloured in them are that note's own — cut from that buffer, and only
        // recut when that buffer moved. The host's list is still refreshed for the
        // host's rows; the two are not the same offsets.
        if let Some(embed) = self.entered.as_mut() {
            let change = embed.note.buffer.borrow().change_id();
            if embed.links_change != change {
                embed.links_change = change;
                embed.links =
                    shale_core::markdown::extract_wikilinks(embed.note.buffer.borrow().text());
            }
        }
        // Re-derived every frame, so the anchor cannot outlive the block it points at.
        self.entered_anchor = None;
        // Resolved before the loop rather than in its header: the resolver reads the
        // host's buffer and the registry, and a borrow held across the body would lock
        // the body out of asking this view about its own folds.
        let bodies = {
            let sources = embeds::OpenFirst {
                notes: &self.notes,
                vault: &vault,
            };
            self.embeds
                .resolve(self.note.buffer.borrow().text(), &sources)
        };
        let mut painted_entered = false;
        for (row, body) in bodies {
            // A row folded away has no display line to hang a body under, and painting
            // one anyway would show content from behind a closed fold.
            let Some(&host) = last_of.get(&row) else {
                continue;
            };
            let block = match body {
                Body::Nothing => continue,
                Body::Query(query) => self.query_block(&query, &vault),
                Body::Badge(badge) => Block {
                    lines: Vec::new(),
                    badge: Some(badge.label),
                    door: Some(badge.embed),
                    current: false,
                    kind: BlockKind::Embed,
                    entered: false,
                    fold: None,
                },
                Body::Lines(rows) => {
                    // The note this block borrows: the shallowest rows in it, because a
                    // nested embed's lines are deeper and belong to another note. (The
                    // first level is depth 1 — `transclude::expand` starts counting at
                    // one — so "the shallowest present" is the test, not "== 0".) The
                    // fold question below is asked of that note.
                    let shallowest = rows.iter().map(|line| line.depth).min().unwrap_or(0);
                    let target = rows
                        .iter()
                        .find(|line| line.depth == shallowest)
                        .and_then(|line| line.origin.as_ref())
                        .map(|origin| origin.path.clone());
                    let mut lines: Vec<BlockLine> = rows
                        .into_iter()
                        .map(|EmbedLine { depth, origin, row }| match row {
                            EmbedRow::Text(text) => BlockLine {
                                door_span: None,
                                text,
                                depth,
                                badge: false,
                                door: None,
                                spans: Vec::new(),
                                phantom: None,
                                grid: None,
                                origin,
                                gutter: Vec::new(),
                            },
                            EmbedRow::Badge(badge) => BlockLine {
                                door_span: None,
                                text: badge.label,
                                depth,
                                badge: true,
                                door: Some(badge.embed),
                                spans: Vec::new(),
                                phantom: None,
                                grid: None,
                                origin: None,
                                gutter: Vec::new(),
                            },
                        })
                        .collect();
                    // One level of editing, so at most one block of the frame is the one
                    // being typed into.
                    let entered = self.entered.as_ref().is_some_and(|embed| {
                        lines
                            .iter()
                            .any(|line| line.origin.as_ref().is_some_and(|o| o.path == embed.path))
                    });
                    // Ruling 16: `za` inside a block folds the embedded note, in this
                    // view's fold state — so the block has to honour that state, or the
                    // fold is a fact the screen never shows.
                    let fold = self.embed_fold(target.as_ref(), entered);
                    if let Some(fold) = &fold {
                        lines.retain(|line| {
                            !line
                                .origin
                                .as_ref()
                                .map(|o| fold.collapsed.get(o.row).copied().unwrap_or(false))
                                .unwrap_or(false)
                        });
                    }
                    let gutter = self.embed_gutter(
                        &lines
                            .iter()
                            .map(|line| line.origin.clone())
                            .collect::<Vec<_>>(),
                    );
                    for (line, gutter) in lines.iter_mut().zip(gutter) {
                        line.gutter = gutter;
                    }
                    Block {
                        entered,
                        fold,
                        lines,
                        badge: None,
                        // A block with content is entered by clicking its rows, which
                        // carry their own `origin`; only a badge needs a door.
                        door: None,
                        current: false,
                        kind: BlockKind::Embed,
                    }
                }
            };
            // The frame is the only place that knows which host row a body hangs off,
            // and while a block is being edited that row is the caret's scroll target.
            if block.entered {
                self.entered_anchor = Some(row);
                self.entered_host_row = Some(row);
                painted_entered = true;
            }
            frame.after.entry(host).or_default().push(block);
        }
        // Ruling Q5: if the block the caret is inside is not on screen any more — the
        // section was deleted, the note went away, the line that asked for it folded —
        // then the caret is editing something that no longer exists here, and it leaves
        // with a line saying so. A *view* block of the same note badges instead,
        // because there is no caret inside it to rescue: the caret decides.
        if !painted_entered {
            self.embed_gone = self.entered.as_ref().map(|embed| embed.path.clone());
        }
    }

    /// Which rows of a block live preview shows as the file holds them: the caret's
    /// and the selection's, and only in the block being edited. A block that is only
    /// being read has no caret inside it, so it reads rendered; preview mode hides
    /// markers everywhere, in the block exactly as in the note.
    fn block_reveal(&self, block: &Block) -> embeds::Reveal {
        if !block.entered || self.view != View::Live {
            return embeds::Reveal::default();
        }
        // The caret's buffer, which while the caret is inside is the embedded note's.
        let buffer = self.buffer.borrow();
        let selection = match self.vim.mode() {
            Mode::Visual | Mode::VisualLine => self.vim.selection_range(&buffer),
            _ => buffer.selection(),
        };
        embeds::Reveal {
            cursor: Some(buffer.cursor()),
            selection,
        }
    }

    /// The block being edited's rows *are* the embedded note's display lines, so the
    /// note's view has to hold the break points this frame just measured. `j`/`k`, the
    /// ruler and the caret's scroll all ask the view where a row's display lines are;
    /// if it was told something other than what was painted, the caret is drawn on one
    /// line and moved from another. A row behind a closed fold gets no segment at all,
    /// which is how the host models a folded row and what makes the vertical motions
    /// step over it.
    fn set_block_segments(
        &mut self,
        block: &Block,
        painted: &[embeds::PaintedRow],
        ranges: &[Vec<(usize, usize)>],
    ) {
        let Some((note, path)) = self
            .entered
            .as_ref()
            .map(|embed| (embed.note.clone(), embed.path.clone()))
        else {
            return;
        };
        let buffer = note.buffer.borrow();
        let mut segments: Vec<Vec<usize>> = (0..buffer.line_count())
            .map(|row| vec![buffer.line_start(row)])
            .collect();
        for (ix, line) in block.lines.iter().enumerate() {
            if line.origin.as_ref().filter(|o| o.path == path).is_none() {
                continue;
            }
            let row = line.origin.as_ref().expect("checked above").row;
            let Some(slot) = segments.get_mut(row) else {
                continue;
            };
            // A segment start is a *buffer* offset: the byte where that display line
            // begins. The first is the row's own start — not the first visible character,
            // which for a heading is two bytes in, because its `# ` is hidden. Getting
            // that wrong does not merely misplace the caret: a blank row's painted map is
            // empty, `offset_for_index(0)` answers 0, and every `j` in the note lands back
            // on row 0. Later breaks come from the painted map, clamped to stay inside the
            // row and in order.
            let line_start = buffer.line_start(row);
            let line_end = buffer.line_end(row);
            *slot = match painted.get(ix) {
                Some(painted) => ranges[ix]
                    .iter()
                    .enumerate()
                    .scan(line_start, |last, (part, (lo, _))| {
                        let start = if part == 0 {
                            line_start
                        } else {
                            painted
                                .map
                                .offset_for_index(*lo)
                                .clamp(line_start, line_end)
                        };
                        let start = start.max(*last);
                        *last = start;
                        Some(start)
                    })
                    .collect(),
                None => vec![line_start],
            };
        }
        if let Some(fold) = &block.fold {
            for (row, hidden) in fold.collapsed.iter().enumerate() {
                if *hidden && let Some(slot) = segments.get_mut(row) {
                    slot.clear();
                }
            }
        }
        self.slot.set_segments(segments);
    }

    /// The cue and counter chips for an embed body's rows (roadmap P7.10 M4),
    /// keyed by the index of the body row each hangs off.
    ///
    /// The scan runs over the joined body — the whole-body rule `paint_body`
    /// already follows, because a callout that opens on one row and closes on
    /// another is invisible to a per-row scan. The third element of each tuple
    /// is the value's digits as a column range within that body row: the edit
    /// lands in the **source note's** buffer, where the row's byte offset is
    /// `line_start(origin.row)` and the columns carry over unchanged.
    fn body_chips(texts: &[String]) -> Vec<(usize, crate::line::GmChip, (usize, usize))> {
        let joined: String = texts.iter().map(|line| format!("{line}\n")).collect();
        // Where each body row starts in the joined text, so a chip's byte range
        // can be stated in row-and-column terms instead.
        let mut starts = Vec::with_capacity(texts.len());
        let mut at = 0usize;
        for line in texts {
            starts.push(at);
            at += line.len() + 1;
        }
        let row_of = |byte: usize| -> usize {
            match starts.binary_search(&byte) {
                Ok(row) => row,
                Err(row) => row.saturating_sub(1),
            }
        };
        let mut out: Vec<(usize, crate::line::GmChip, (usize, usize))> =
            shale_core::chips::cues(&joined)
                .into_iter()
                .filter(|cue| cue.anchor.is_some())
                .map(|cue| (row_of(cue.row_end), crate::line::GmChip::Cue(cue), (0, 0)))
                .collect();
        for counter in shale_core::chips::counters(&joined) {
            let row = row_of(counter.row_end);
            let digits = (
                counter.value_range.0 - starts[row],
                counter.value_range.1 - starts[row],
            );
            out.push((row, crate::line::GmChip::Counter(counter), digits));
        }
        out.sort_by_key(|(row, _, _)| *row);
        out
    }

    /// The cue and counter chips of the block being edited, keyed by the buffer
    /// byte their row ends at — the embedded note scanned whole, because the
    /// note is under the caret and its byte ranges are the ones the click splices.
    /// Cached against the embedded buffer's change id like the host's scan.
    fn embed_gm_chips(&mut self) -> &[(usize, crate::line::GmChip)] {
        let Some(embed) = self.entered.as_ref() else {
            return &[];
        };
        let id = embed.note.buffer.borrow().change_id();
        if self
            .embed_gm_cache
            .as_ref()
            .is_some_and(|(cached, _)| *cached != id)
        {
            self.embed_gm_cache = None;
        }
        if self.embed_gm_cache.is_none() {
            let text = embed.note.buffer.borrow().text().to_string();
            let mut chips: Vec<(usize, crate::line::GmChip)> = shale_core::chips::cues(&text)
                .into_iter()
                .filter(|cue| cue.anchor.is_some())
                .map(|cue| (cue.row_end, crate::line::GmChip::Cue(cue)))
                .collect();
            chips.extend(
                shale_core::chips::counters(&text)
                    .into_iter()
                    .map(|counter| (counter.row_end, crate::line::GmChip::Counter(counter))),
            );
            chips.sort_by_key(|(at, _)| *at);
            self.embed_gm_cache = Some((id, chips));
        }
        self.embed_gm_cache
            .as_ref()
            .map(|(_, chips)| chips.as_slice())
            .unwrap_or_default()
    }

    /// The phantom rows for a run of blocks, in order: a collapsed block's count first
    /// (there is only one line of it), then the lines it would add.
    ///
    /// They are shaped at the note's body size rather than the host row's, because the
    /// lines a proposal brings are new text, not a heading the note already had.
    ///
    /// `width` is what the host's own rows get to wrap in, and `wrappers` are the note's:
    /// a block's rows are measured with the same faces and sizes, or a break point lands
    /// in the middle of a word the paint is still drawing whole.
    pub(crate) fn phantom_lines(
        &mut self,
        blocks: &[Block],
        char_width: Pixels,
        editor: gpui::Entity<MarkdownEditor>,
        width: Pixels,
        wrappers: &mut [LineWrapperHandle],
    ) -> Vec<gpui::AnyElement> {
        let mut out = Vec::new();
        for block in blocks {
            if let Some(badge) = block.badge.clone() {
                out.push(
                    PhantomLine {
                        door_span: None,
                        gm: None,
                        text: badge.into(),
                        grid: None,
                        char_width,
                        family: self.font_family.clone(),
                        size: self.font_size,
                        palette: Rc::clone(&self.palette),
                        kind: match block.kind {
                            BlockKind::Proposal => PhantomKind::Badge,
                            BlockKind::Embed => PhantomKind::EmbedBadge,
                            BlockKind::Query => PhantomKind::Header,
                        },
                        door: block.door.clone(),
                        current: block.current,
                        indent: 0,
                        spans: Vec::new(),
                        origin: None,
                        gutter: Vec::new(),
                        hits: Rc::clone(&self.phantom_hits),
                    }
                    .into_any_element(),
                );
            }
            // An embed's rows are dressed the way live preview dresses the note's own:
            // scanned over the **whole body at once** (a fence that opens on one row and
            // closes on another is invisible to a per-row scan), then markers hidden and
            // the spans re-based onto what is actually painted. A proposal's rows are
            // not: proposed text is a change being offered, and the syntax it carries is
            // part of what the reader is being asked to accept.
            let texts: Vec<String> = block.lines.iter().map(|l| l.text.clone()).collect();
            // An entered block is painted from the embedded note's own buffer, so each
            // row's paint is anchored where that row starts in the note. The rest of
            // the frame's rows are pictures and need no anchor.
            let starts: Vec<usize> = if block.entered {
                let embed = self
                    .entered
                    .as_ref()
                    .expect("an entered block has a caret note");
                block
                    .lines
                    .iter()
                    .map(|line| {
                        line.origin
                            .as_ref()
                            .filter(|o| o.path == embed.path)
                            .map(|o| embed.note.buffer.borrow().line_start(o.row))
                            .unwrap_or(0)
                    })
                    .collect()
            } else {
                Vec::new()
            };
            let painted = if block.kind == BlockKind::Embed {
                embeds::paint_body(&texts, &starts, self.block_reveal(block))
            } else {
                Vec::new()
            };
            // The cue and counter chips for this block's rows (roadmap P7.10 M4).
            // A view block's rows are pictures of another note, so the scan runs
            // over the joined body — the same whole-body rule `paint_body` uses,
            // because a callout that opens on one row and closes on another is
            // only visible to a scan that sees both — and each chip is keyed to
            // the body row it hangs off, with the value's digits stated as a
            // column range within that row. The anchor is derived from the body
            // slice: a section embed carries its own heading, and a slice that
            // starts below the heading reads unanchored rather than inventing one
            // (EDGE-C7, one level down).
            // An entered block scans its buffer whole — the note is under the
            // caret, and the ranges are buffer bytes.
            let body_chips: Vec<(usize, crate::line::GmChip, (usize, usize))> =
                if block.kind == BlockKind::Embed && !block.entered {
                    Self::body_chips(&texts)
                } else {
                    Vec::new()
                };
            let embed_chips: Vec<(usize, crate::line::GmChip)> = if block.entered {
                self.embed_gm_chips().to_vec()
            } else {
                Vec::new()
            };
            // Where each row breaks. A block has no viewport of its own — the host
            // scrolls, ruling 12 — so a row longer than the pane would simply leave the
            // frame with no way back. A nested row has less room by the step its depth
            // costs it; the block being edited sits at the host's own margin.
            let ranges: Vec<Vec<(usize, usize)>> = block
                .lines
                .iter()
                .enumerate()
                .map(|(ix, line)| {
                    let room = (width - px(line.depth as f32 * INDENT_STEP)).max(px(0.));
                    match painted.get(ix) {
                        Some(row) if !line.badge => embeds::wrap_body(
                            std::slice::from_ref(row),
                            room,
                            wrappers,
                            &self.palette,
                        )
                        .pop()
                        .unwrap_or_else(|| vec![(0, row.text.len())]),
                        // A query row wraps only when it is prose; a table row keeps its
                        // columns whole.
                        _ if block.kind == BlockKind::Query => {
                            super::query_view::row_ranges(line, room, wrappers, &self.palette)
                        }
                        // A badge is one line by construction.
                        _ => vec![(0, line.text.len())],
                    }
                })
                .collect();
            // The block being edited's rows go in one wrapper, so the block has one
            // pointer handler rather than one per row.
            let mut rows: Vec<gpui::AnyElement> = Vec::new();
            for (ix, line) in block.lines.iter().enumerate() {
                let (full, full_spans) = match (block.kind, line.badge) {
                    (BlockKind::Embed, false) => {
                        (painted[ix].text.clone(), painted[ix].spans.clone())
                    }
                    // A stopped embed is a name, not markdown: it keeps the link
                    // colour and nothing else.
                    // A query row keeps the spans the table builder chose; a proposal's
                    // rows have none, because proposed text is not styled.
                    _ => (line.text.clone(), line.spans.clone()),
                };
                for (part, &(lo, hi)) in ranges[ix].iter().enumerate() {
                    // What belongs to the row belongs to its first display line: the
                    // gutter dot and the block's rule mark the row, not every piece of
                    // it. A markdown span that straddles a break becomes two, each
                    // measured from the piece it now lives on.
                    let first = part == 0;
                    let last = part + 1 == ranges[ix].len();
                    let spans: Vec<(usize, usize, shale_core::mdstyle::Style)> = full_spans
                        .iter()
                        .filter(|(s, e, _)| *s < hi && *e > lo)
                        .map(|span| (span.0.max(lo) - lo, span.1.min(hi) - lo, span.2))
                        .collect();
                    // The block being edited is not a picture: its rows are line elements
                    // over the embedded buffer, which is what gives them a caret, a
                    // selection and a click that lands on the right byte (roadmap P4.0b).
                    if block.entered
                        && !line.badge
                        && let (Some(origin), Some(row)) = (line.origin.as_ref(), painted.get(ix))
                    {
                        // A closed fold's marker belongs to the row, and like the host's
                        // it rides the row's last display line rather than every piece.
                        let fold = last
                            .then(|| {
                                block
                                    .fold
                                    .as_ref()
                                    .and_then(|fold| fold.marker.get(origin.row).cloned()?)
                            })
                            .flatten();
                        rows.push(
                            self.embed_line(
                                origin,
                                row,
                                (lo, hi),
                                fold,
                                char_width,
                                &editor,
                                if first { &line.gutter } else { &[] },
                                &embed_chips,
                            )
                            .into_any_element(),
                        );
                        continue;
                    }
                    out.push(
                        PhantomLine {
                            // A cell's door answers for its cell; a row that is the
                            // block's whole width keeps its whole band.
                            door_span: line.door_span,
                            // The session-linked chip for this row (roadmap P7.10 M4,
                            // EDGE-C11): scanned from the joined body and keyed to this
                            // row, it rides only the row's last display piece — the way
                            // the host's own rows put a readout on the row's end. The
                            // click's payload is addressed to the note this row was cut
                            // from, because these pixels are a picture of that note's
                            // row: the digits travel as a column range within the row,
                            // and the freshness re-check happens there, not here. A row
                            // with no origin is a picture with nothing to answer for,
                            // and a cue with no title paints its hint and copies nothing
                            // (ruling F) — both leave the click to the row's ordinary
                            // answer.
                            gm: if last {
                                body_chips.iter().find(|(row, _, _)| *row == ix).map(
                                    |(_, chip, digits)| {
                                        let action = match (&chip, line.origin.as_ref()) {
                                            (crate::line::GmChip::Cue(cue), _) => cue
                                                .copy
                                                .clone()
                                                .map(|copy| crate::line::GmAction::Copy {
                                                    label: cue.title.clone().unwrap_or_else(|| {
                                                        copy.lines().next().unwrap_or("").into()
                                                    }),
                                                    copy,
                                                }),
                                            (
                                                crate::line::GmChip::Counter(counter),
                                                Some(origin),
                                            ) => Some(crate::line::GmAction::Tick {
                                                path: origin.path.clone(),
                                                row: origin.row,
                                                digits: *digits,
                                                value: counter.value,
                                                max: counter.max,
                                                title: counter.title.clone(),
                                            }),
                                            // A counter row with no origin has no note to
                                            // edit: the bar paints, the click answers nothing.
                                            (crate::line::GmChip::Counter(_), None) => None,
                                        };
                                        crate::line::PhantomChip {
                                            chip: chip.clone(),
                                            action,
                                        }
                                    },
                                )
                            } else {
                                None
                            },
                            text: full[lo..hi].to_string().into(),
                            family: self.font_family.clone(),
                            // A heading inside an embedded note is sized like a heading of
                            // that level anywhere else in the app.
                            size: match painted.get(ix).and_then(|row| row.heading) {
                                Some(level) => theme::font_size(level, self.font_size),
                                None => self.font_size,
                            },
                            palette: Rc::clone(&self.palette),
                            kind: line.phantom.unwrap_or(match (block.kind, line.badge) {
                                (BlockKind::Proposal, _) => PhantomKind::Added,
                                (BlockKind::Embed, true) => PhantomKind::EmbedBadge,
                                (BlockKind::Embed, false) => PhantomKind::Embed,
                                (BlockKind::Query, _) => PhantomKind::Row,
                            }),
                            current: block.current,
                            indent: line.depth,
                            spans,
                            // The row's address travels with it to the paint, which is where
                            // the on-screen band gets paired back up with it.
                            origin: line.origin.clone(),
                            door: line.door.clone(),
                            grid: line.grid.clone(),
                            char_width,
                            gutter: if first {
                                line.gutter.clone()
                            } else {
                                Vec::new()
                            },
                            hits: Rc::clone(&self.phantom_hits),
                        }
                        .into_any_element(),
                    );
                }
            }
            if block.entered {
                // The block's rows are the embedded note's display lines: hand its view
                // the break points and the folds this frame painted, so the caret's
                // motions, the ruler and the paint all agree about what is on screen.
                self.set_block_segments(block, &painted, &ranges);
            }
            if !rows.is_empty() {
                // A word inside the block being edited is a word the checker is
                // looking at, so the pointer asks about it the way it asks about the
                // note's own. Which row it is asking about comes from the bands this
                // frame painted, and the number it reports is tagged as the other
                // note's — the window cannot tell that from the number alone.
                out.push(
                    gpui::div()
                        .w_full()
                        .children(rows)
                        .on_mouse_move({
                            let editor = editor.clone();
                            move |event: &gpui::MouseMoveEvent, _window, cx| {
                                let at = event.position;
                                let asked =
                                    editor.read_with(cx, |editor, _cx| editor.embed_hover_at(at));
                                if let Some((row, offset)) = asked {
                                    editor.update(cx, |_, cx| {
                                        cx.emit(crate::editor::EditorEvent::Hovered {
                                            offset,
                                            line: crate::editor::LineRef::Embed(row),
                                            at,
                                        })
                                    });
                                }
                            }
                        })
                        .into_any_element(),
                );
            }
        }
        out
    }

    /// One row of the entered embed, as the same element a note paints its own rows
    /// with — same runs, same caret, same selection, same click-to-offset — measured
    /// from the embedded note's buffer instead of this tab's (roadmap P4.0b).
    ///
    /// It hangs inside the host's wrapper div rather than joining the scroller's
    /// children, so the display-line index space stays the host's and the scroll
    /// target of a caret in the block is the host line the block hangs off.
    // The arguments are the row's paint context, not a bag of options; bundling them
    // into a struct would cost a copy per row for no clarity win. Same ruling as
    // `shale_core::transclude`.
    #[allow(clippy::too_many_arguments)]
    fn embed_line(
        &self,
        origin: &shale_core::transclude::Origin,
        painted: &embeds::PaintedRow,
        segment: (usize, usize),
        fold: Option<shale_core::fold::FoldMark>,
        char_width: Pixels,
        editor: &gpui::Entity<MarkdownEditor>,
        gutter: &[GutterMark],
        embed_chips: &[(usize, crate::line::GmChip)],
    ) -> LineElement {
        let embed = self
            .entered
            .as_ref()
            .expect("only the entered block reaches here");
        let buffer = embed.note.buffer.borrow();
        // The row's painted map covers the whole buffer row; a soft-wrapped row hands
        // one segment of it to this element, and the slice keeps the note offsets the
        // segment came from. `start..end` is the buffer span the segment stands for,
        // hidden markers inside it included, which is what the host's display lines
        // hand their elements too.
        // A row that paints nothing — an empty line, or one whose every byte is a hidden
        // marker — has no piece in its map, and a map with no pieces answers an index
        // question with byte 0 of the buffer: a byte belonging to some other row. So the
        // blank row was tested against `0..0`, the caret never matched it and drew nothing,
        // and a click on it landed at the top of the note (user report, 2026-11-08). The
        // row's own line span is the answer, which is what the note's own rows are handed
        // for a blank line by `PieceMap::identity`.
        let blank = painted.map.first_offset().is_none();
        let start = if blank {
            buffer.line_start(origin.row)
        } else {
            painted.map.offset_for_index(segment.0)
        };
        let end = if blank {
            buffer.line_end(origin.row)
        } else {
            painted.map.offset_for_index(segment.1)
        };
        let map = painted.map.slice(segment.0, segment.1);
        let text = map.painted_text(buffer.text());
        let cursor = buffer.cursor();
        // The embedded note's own wiki-links on this row: coloured like links, and
        // followed by `gd` or ctrl-click, because a link inside a block you are typing
        // into that does nothing is a hole in the block, not in the note.
        // The checker's notes for this note, clipped to the row — the server is looking
        // at this buffer while the caret is inside it.
        let marks: Vec<(usize, usize)> = embed
            .marks
            .iter()
            .filter(|(s, e)| *s < end && *e > start)
            .map(|&(s, e)| (s.max(start), e.min(end)))
            .collect();
        let links: Vec<(usize, usize, bool)> = embed
            .links
            .iter()
            .filter(|link| link.start < end && link.end > start)
            .map(|link| {
                (
                    link.start.max(start),
                    link.end.min(end),
                    self.is_known(&link.target),
                )
            })
            .collect();
        let selection = match self.vim.mode() {
            Mode::Visual | Mode::VisualLine => self.vim.selection_range(&buffer),
            _ => buffer.selection(),
        };
        // Which piece holds the caret is a buffer question, not a row-number one: once
        // the row wraps or folds, the note's display index and the block's row have
        // stopped being the same number. `holds_caret` below already says which piece
        // owns the byte, in buffer offsets, which is the only space both agree on.
        let line_sel = selection.and_then(|(anchor, head)| {
            let (lo, hi) = (anchor.min(head), anchor.max(head));
            if hi <= start || lo >= end {
                return None;
            }
            let s = map.index_for_offset(lo);
            let e = map.index_for_offset(hi);
            (e > s).then_some((s, e))
        });
        // A wrapped row belongs to one segment for caret purposes: the boundary between
        // two segments goes to the later one, except at the end of the row, where there
        // is no later one and the caret sits after the last character.
        // ...but only on the row the caret is actually on, compared in *buffer rows*:
        // the second half of the test is true for every row above the caret (their last
        // piece ends at its line end, and the cursor is past them), so without it a `G`
        // paints a caret down the whole block.
        let holds_caret = buffer.row_col(cursor).0 == origin.row
            && cursor >= start
            && (cursor < end || end == buffer.line_end(origin.row));
        let cursor_col =
            (self.view != View::Preview && holds_caret).then(|| map.index_for_offset(cursor));
        LineElement {
            editor: editor.clone(),
            embed: true,
            row: origin.row,
            index: origin.row,
            start,
            end,
            text: text.into(),
            map,
            hidden: Vec::new(),
            quotes: Vec::new(),
            line_sel,
            cursor_col,
            cursor_dim: self.cursor_dim,
            insert: self.vim.mode() == Mode::Insert,
            // The embedded note's own links on this row: a link inside a block you are
            // typing into that does nothing is a hole in the block, not in the note.
            links,
            spans: painted.buffer_spans.clone(),
            // The band, from the same scan that dressed the row.
            frontmatter: painted.frontmatter,
            // The checker's notes for this note, clipped to the row: the server holds
            // this buffer while the caret is inside it.
            marks,
            // No search matches: `/` asks the note's own buffer and stops at the seam,
            // so there is nothing to draw in a block that belongs to another note.
            hits: Vec::new(),
            active: None,
            size: match painted.heading {
                Some(level) => theme::font_size(level, self.font_size),
                None => self.font_size,
            },
            dim: 1.0,
            block: false,
            rule: false,
            callout: None,
            callout_mark: false,
            table: None,
            image: None,
            // An entered embed's block is painted from another note's buffer, and
            // its pictures are not resolved here: the seam shows text.
            inline_images: Vec::new(),
            char_width,
            palette: Rc::clone(&self.palette),
            fold,
            diff: None,
            // A phantom row is not the user's line, so it cannot ask for a readout.
            chip: None,
            // A `!r` in an embedded row is the other note's business; the badge, like
            // the readout chip, belongs to the host's rows.
            roll_badge: None,
            // Cue and counter chips inside the entered block come from the embedded
            // note's own scan (roadmap P7.10 M4, EDGE-C12): the note is under the
            // caret, so the click splices this buffer's bytes — the same identity
            // rule as the host's chips, one buffer over. The chip hangs off the row
            // it was scanned from, keyed by that row's end byte, which is exactly
            // the `end` the row's last display segment carries.
            gm: embed_chips
                .iter()
                .find(|(at, _)| *at == end)
                .map(|(_, chip)| chip.clone()),
            gutter: gutter.to_vec(),
        }
    }
}
