//! The initiative tracker's window half (roadmap P7.1).
//!
//! Four keys and five command words, all of them answering the same way: ask the
//! editor what the verb did to the buffer, then say what happened in the status line.
//! The tracker holds no state of its own — the turn is a `>` in a cell of the note, the
//! round is a `round:` property — so there is nothing here to keep in sync with the
//! file, no panel to refresh, and no clock of the app's own (the manual-tables rule).
//!
//! The verbs that carry a number (`:damage 14`, `:heal 8`, `:condition prone 2`,
//! `:round 3`) arrive through the command line, which is the only door that can carry
//! an argument; the argument-free forms (`]t`, `[t`, `:inspect`, bare `:round`) are
//! actions, so the palette and the keys reach the same handlers.

use gpui::{Context, Window};
use shale_core::initiative::Direction;

use crate::acts::{InspectStatblock, RoundNext, SortRows, TurnNext, TurnPrev};
use crate::editor::MarkdownEditor;

use super::Workspace;

impl Workspace {
    /// `]t` and the palette's **Next turn**: the marker walks one row down, wrapping at
    /// the bottom, and the row it leaves ticks its timed conditions.
    pub(super) fn turn_next(&mut self, _: &TurnNext, _window: &mut Window, cx: &mut Context<Self>) {
        self.tracker(
            "turn",
            |editor, cx| editor.tracker_turn(Direction::Next, cx),
            cx,
        );
    }

    /// `[t` and the palette's **Previous turn**: the same walk upwards, wrapping at the
    /// top. Moving backwards does not un-tick anything — a tick is a fact about a turn
    /// that already happened.
    pub(super) fn turn_prev(&mut self, _: &TurnPrev, _window: &mut Window, cx: &mut Context<Self>) {
        self.tracker(
            "turn",
            |editor, cx| editor.tracker_turn(Direction::Previous, cx),
            cx,
        );
    }

    /// `:inspect` and the palette's **Inspect the marked combatant**: one
    /// `![[<combatant>#statblock]]` line directly under the table, rewritten rather
    /// than stacked.
    pub(super) fn inspect_statblock(
        &mut self,
        _: &InspectStatblock,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.tracker("inspect", |editor, cx| editor.tracker_inspect(cx), cx);
    }

    /// Bare `:round` and the palette's **Advance the round**: the note's `round:`
    /// property goes up by one, or starts at one.
    pub(super) fn round_next(
        &mut self,
        _: &RoundNext,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.tracker("round", |editor, cx| editor.tracker_round(None, cx), cx);
    }

    /// `:sort` and the palette's **Sort the rows by initiative**: the body rows are put
    /// in initiative order and the `Pos` column is written to match (ruling 11). The GM
    /// asked for the order so the tedium of re-sorting the list by hand goes away;
    /// nothing sorts itself, and one `u` puts the GM's own order back.
    pub(super) fn sort_rows(&mut self, _: &SortRows, _window: &mut Window, cx: &mut Context<Self>) {
        self.tracker("sort", |editor, cx| editor.tracker_sort(cx), cx);
    }

    /// The command-line forms, which are the only ones with an argument:
    /// `:damage n`, `:heal n`, `:condition name [n]`, `:round n`.
    pub(crate) fn tracker_command(&mut self, verb: TrackerVerb, cx: &mut Context<Self>) {
        match verb {
            TrackerVerb::Damage(n) => self.tracker(
                "damage",
                move |editor, cx| editor.tracker_hp(n, true, cx),
                cx,
            ),
            TrackerVerb::Heal(n) => self.tracker(
                "heal",
                move |editor, cx| editor.tracker_hp(n, false, cx),
                cx,
            ),
            TrackerVerb::Condition(name, count) => self.tracker(
                "condition",
                move |editor, cx| editor.tracker_condition(name.as_deref(), count, cx),
                cx,
            ),
            TrackerVerb::Round(n) => {
                self.tracker("round", move |editor, cx| editor.tracker_round(n, cx), cx)
            }
        }
    }

    /// The one shape every verb shares: the editor in hand, its answer, and the status
    /// line that reports it. A refusal is *said*, not swallowed — the reader needs to
    /// know whether the number landed, and the way out (`]t to pick a turn`, `:live`)
    /// comes from the editor's own words.
    fn tracker<F>(&mut self, what: &str, run: F, cx: &mut Context<Self>)
    where
        F: FnOnce(
            &mut MarkdownEditor,
            &mut Context<MarkdownEditor>,
        ) -> Result<crate::editor::initiative::Done, String>,
    {
        let Some(editor) = self.pane().active_tab().editor().cloned() else {
            self.say(format!("{what} needs an open note"), cx);
            return;
        };
        match editor.update(cx, |editor, cx| run(editor, cx)) {
            Ok(done) => self.say(done.said, cx),
            Err(reason) => self.say(format!("{what}: {reason}"), cx),
        }
        cx.notify();
    }
}

/// The argument-carrying tracker verbs, as the command line spells them.
pub(crate) enum TrackerVerb {
    /// `:damage n`: subtract from the marked row's HP. Below zero is a real number.
    /// `None` is the bare word, which the verb refuses rather than guessing an amount.
    Damage(Option<i64>),
    /// `:heal n`: add to it, capped at the maximum when the cell carries one.
    Heal(Option<i64>),
    /// `:condition name [n]`: set, count, or (with no number) clear one entry. `None`
    /// for the name is the bare word.
    Condition(Option<String>, Option<i64>),
    /// `:round n`: say what round it is.
    Round(Option<i64>),
}
