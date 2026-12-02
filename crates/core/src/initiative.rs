//! The initiative table (roadmap P7.1): a plain markdown table the app reads as a fight.
//!
//! The ruled shape (`brainstorm.md`, "Initiative tracker ✅"; the one-special-table parent
//! rule in the same file) is that the **table is the state**. Everything here is therefore
//! a function over the note's text: the turn is a `>` at the start of one row's first cell,
//! the round is the note's `round:` property, and every act is a byte-range replacement the
//! caller splices into the buffer like any other edit. Nothing here keeps state, watches a
//! clock, or advances anything on its own — the manual-tables parent rule refuses a feature
//! whose value comes from not having to update the table itself.
//!
//! The design record, the edge ledger and the milestones are in `initiative-plan.md`.
//!
//! # What makes a table an initiative table
//!
//! Its header row holds a cell that reads `Init` or `Initiative` (trimmed, case-insensitive).
//! That is the whole test — no config key, no frontmatter declaration, no naming convention
//! on the note. A table without it is a plain table and gets no mode, which is what the
//! one-special-table ruling requires: the initiative view is the only table in the toolkit
//! with a cursor, and the header is where the reader said so.
//!
//! # Edits
//!
//! An act answers with [`Edit`]s — byte ranges and their replacements — sorted **highest
//! offset first**, so a caller can apply them in order against one buffer without any later
//! range drifting out from under an earlier one.

use crate::frontmatter;
use crate::table::{Table, tables};

/// One replacement: put `text` where `text[start..end]` is now. Same shape as
/// [`crate::mdstyle::section::Edit`], for the same reason: the buffer takes ranges.
pub type Edit = (usize, usize, String);

/// The character that marks the row whose turn it is, at the start of that row's first
/// cell. It is text, so `:raw` shows it, an agent reading the file sees it, and `u` takes
/// it back (ruling 3).
pub const TURN_MARK: char = '>';

/// The property that holds the round (ruling 4). Case-significant, like every other key.
pub const ROUND_KEY: &str = "round";

/// The anchor `:inspect` embeds: `![[morgoth#statblock]]` (ruled in `brainstorm.md`).
pub const STATBLOCK: &str = "statblock";

/// Which way `]t` / `[t` move the turn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    /// Down the table, wrapping to the first body row past the last.
    Next,
    /// Up the table, wrapping to the last body row before the first.
    Previous,
}

/// Which of the mode's columns the table names, by header text.
///
/// `init` is the column that made the table an initiative table, and the mode never reads
/// its values — the rows are in turn order because the GM put them there (ruling 2). The
/// other three are optional: a table that does not name one simply has no verb for it, and
/// the verb that needs it refuses by column name rather than guessing a column by position.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Columns {
    /// The `Init` / `Initiative` column. Always present — it is the test.
    pub init: usize,
    /// The `Combatant` column (also answering `Name` and `Who`), for `:inspect`.
    pub combatant: Option<usize>,
    /// The `HP` column, for `:damage` and `:heal`.
    pub hp: Option<usize>,
    /// The `Conditions` column (also answering `Condition`), for `:condition`.
    pub conditions: Option<usize>,
}

/// One initiative table in a note, with the columns it names.
///
/// **Its ranges belong to the text it was found in.** An act answers with byte ranges of
/// *that* text, so a caller who applies an edit re-finds the fight against the new text
/// before asking for the next one — which is what the app does anyway, since the buffer is
/// what it re-reads after every edit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fight {
    /// The table itself: header row, delimiter row, then the body rows in turn order.
    pub table: Table,
    /// Which columns the header names.
    pub columns: Columns,
}

impl Fight {
    /// The initiative table containing `offset`, if the caret stands in one.
    ///
    /// The header and the delimiter row count as standing in the table: the verbs act on
    /// the marked row rather than on the caret's row, so a caret on the rule is not a
    /// refusal (EDGE-I2).
    pub fn at(text: &str, offset: usize) -> Option<Fight> {
        let table = tables(text)
            .into_iter()
            .find(|table| table.row_at(offset).is_some() && header_names_init(table, text))?;
        let columns = columns_of(&table, text);
        Some(Fight { table, columns })
    }

    /// The rows the turn walks: everything below the delimiter, in file order.
    pub fn body_rows(&self) -> impl Iterator<Item = usize> + '_ {
        self.table.delimiter + 1..self.table.rows.len()
    }

    /// The row whose turn it is, as an index into `table.rows`, or `None` when the table
    /// holds no marker (EDGE-I4).
    ///
    /// Several markers — typed by hand, or left behind by a merge — are not a vote: the
    /// first is the turn, and any move clears them all (EDGE-I5).
    pub fn turn_row(&self, text: &str) -> Option<usize> {
        self.body_rows().find(|&row| {
            first_cell(&self.table, row).is_some_and(|cell| mark_len_in(text, cell).is_some())
        })
    }

    /// The row the turn lands on moving `dir` from `from`.
    ///
    /// With no turn yet, both directions land on the first body row: the key that first
    /// puts a marker down is the GM saying "start", not "start from nowhere".
    pub fn next_row(&self, from: Option<usize>, dir: Direction) -> Option<usize> {
        let rows: Vec<usize> = self.body_rows().collect();
        let first = *rows.first()?;
        // No turn yet: both directions mean "start", and starting is the first row — the
        // key that puts the first marker down does not also walk off it.
        let Some(current) = from else {
            return Some(first);
        };
        // A turn marked on a row the table no longer holds (deleted under the marker)
        // restarts at the top rather than refusing (EDGE-I6).
        let Some(at) = rows.iter().position(|&r| r == current) else {
            return Some(first);
        };
        Some(match dir {
            Direction::Next => rows.get(at + 1).copied().unwrap_or(first),
            // Before the first row is the last one: the turn walks a ring.
            Direction::Previous => match at.checked_sub(1) {
                Some(prev) => rows[prev],
                None => *rows.last()?,
            },
        })
    }

    /// The edits that move the turn to `to`, clearing every marker in the table first.
    ///
    /// Moving off a row also ticks that row's timed conditions down (ruling 7), and the
    /// tick rides the same answer so the caller can make the whole move one undo group.
    /// The row being left is reported so the status line can say what happened.
    pub fn move_turn(&self, text: &str, from: Option<usize>, to: usize) -> TurnMove {
        let mut edits: Vec<Edit> = Vec::new();
        // Clear every marker in the table, then write the one that is now true.
        for row in self.body_rows() {
            let Some(cell) = first_cell(&self.table, row) else {
                continue;
            };
            if let Some(len) = mark_len_in(text, cell) {
                edits.push((cell.start, cell.start + len, String::new()));
            }
        }
        if let Some(cell) = first_cell(&self.table, to) {
            if mark_len_in(text, cell).is_none() {
                edits.push((cell.start, cell.start, TURN_MARK.to_string()));
            }
        }
        // The tick belongs to the row the turn *left*, and only when a turn was actually
        // somewhere before: putting the first marker down changes no one's conditions.
        let mut ticked = None;
        if let Some(from) = from.filter(|from| *from != to) {
            if let Some(cell) = self.cell_of(from, self.columns.conditions) {
                // A table whose Conditions column *is* its first column holds the turn mark
                // inside the same cell: the tick reads and writes the cell *after* the mark,
                // so the two edits never overlap and the mark is never doubled.
                let mark = mark_len_in(text, cell).unwrap_or(0);
                let old = &cell_text(text, cell)[mark..];
                let (new, changed) = tick_conditions(old);
                if changed > 0 && new != old {
                    edits.push((cell.start + mark, cell.end, new));
                    ticked = Some(from);
                }
            }
        }
        edits.sort_by_key(|(start, _, _)| std::cmp::Reverse(*start));
        TurnMove { edits, to, ticked }
    }

    /// The cell at `(row, column)`, or `None` when the table names no such column or the
    /// row has run out of cells.
    pub fn cell_of(&self, row: usize, column: Option<usize>) -> Option<&crate::table::Cell> {
        let column = column?;
        self.table.rows.get(row)?.cells.get(column)
    }

    /// The text of the cell at `(row, column)`, empty when there is no such cell.
    pub fn cell<'a>(&self, text: &'a str, row: usize, column: Option<usize>) -> &'a str {
        self.cell_of(row, column)
            .map(|cell| cell_text(text, cell))
            .unwrap_or("")
    }

    /// The text of a cell with the turn mark taken off its front.
    ///
    /// A table whose `HP` or `Combatant` column *is* its first column carries the mark
    /// inside that cell, and the verb reading it wants the author's value, not the mark.
    pub fn cell_body<'a>(&self, text: &'a str, row: usize, column: Option<usize>) -> &'a str {
        let cell = match self.cell_of(row, column) {
            Some(cell) => cell,
            None => return "",
        };
        let mark = mark_len_in(text, cell).unwrap_or(0);
        &cell_text(text, cell)[mark..]
    }

    /// The line `:inspect` would write for the marked row: one
    /// `![[<combatant>#statblock]]`, built from the combatant cell whether it holds a
    /// wikilink or plain text (ruling 8).
    pub fn statblock_line(&self, text: &str, row: usize) -> Result<String, String> {
        let Some(column) = self.columns.combatant else {
            return Err("the table has no Combatant column".to_string());
        };
        let cell = self.cell_body(text, row, Some(column)).trim();
        let Some(target) = link_target(cell) else {
            return Err("the marked row's Combatant cell is empty".to_string());
        };
        Ok(format!("![[{target}#{STATBLOCK}]]"))
    }

    /// Who the row names, for the status line: the Combatant cell's link target or
    /// plain text, and failing that whatever the first cell says with the mark off.
    /// `None` is a row that names no one, which the caller says out loud rather than
    /// printing an empty name.
    pub fn name_at(&self, text: &str, row: usize) -> Option<String> {
        let named = |column: Option<usize>| -> Option<String> {
            let cell = self.cell_body(text, row, column).trim();
            link_target(cell).map(|name| name.to_string())
        };
        // The first cell is where the mark lives, so its *body* is the fallback name.
        let first = self.table.rows.get(row)?.cells.first()?.column;
        named(self.columns.combatant)
            .or_else(|| named(Some(first)))
            .filter(|name| !name.is_empty())
    }

    /// The edit that puts `line` directly under the table: rewriting the statblock line
    /// that is already there rather than stacking a second one (ruling 8), and inserting a
    /// line when the row below the table is something else (EDGE-I16).
    pub fn statblock_edit(&self, text: &str, line: &str) -> Edit {
        let last = self.table.rows.last().map(|row| row.end).unwrap_or(0);
        // The line after the table's last row, if the note has one.
        let after = last + 1;
        if after < text.len() {
            let end = text[after..].find('\n').map_or(text.len(), |at| after + at);
            if is_statblock_line(&text[after..end]) {
                return (after, end, line.to_string());
            }
        }
        (last, last, format!("\n{line}"))
    }
}

/// What moving the turn did, in the shape the caller reports.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TurnMove {
    /// The replacements, highest offset first, ready to splice in order.
    pub edits: Vec<Edit>,
    /// The row the turn is on now.
    pub to: usize,
    /// The row whose conditions were ticked, when the move ticked any.
    pub ticked: Option<usize>,
}

/// What the paint needs to know about the rows of every initiative table in a note.
///
/// The renderer asks once per frame and indexes the answer by buffer row, so the
/// tracker's paint costs one table scan rather than one per keystroke (EDGE-I15). It
/// reads only what the text says: a row is marked because its first cell starts with
/// the mark, and a row is down because its HP cell reads at or below zero.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RowMark {
    /// The buffer row this mark belongs to.
    pub row: usize,
    /// The row whose turn it is: its first cell carries the mark.
    pub turn: bool,
    /// Its HP cell reads at or below zero — dead or dying.
    pub down: bool,
}

/// Every initiative table's row marks, in file order. A note with no initiative table
/// answers with nothing, which is the one-special-table rule doing its work: a plain
/// table gets no bar and no dimming.
pub fn marks(text: &str) -> Vec<RowMark> {
    let mut out = Vec::new();
    for table in tables(text) {
        if !header_names_init(&table, text) {
            continue;
        }
        let columns = columns_of(&table, text);
        let fight = Fight { table, columns };
        let turn = fight.turn_row(text);
        for position in fight.body_rows() {
            out.push(RowMark {
                row: fight.table.rows[position].row,
                turn: Some(position) == turn,
                down: fight
                    .columns
                    .hp
                    .is_some_and(|hp| is_down(fight.cell_body(text, position, Some(hp)))),
            });
        }
    }
    out
}

/// Whether the table's header row names an initiative column.
fn header_names_init(table: &Table, text: &str) -> bool {
    let Some(header) = table.rows.first() else {
        return false;
    };
    header
        .cells
        .iter()
        .any(|cell| is_init_header(cell_text(text, cell).trim()))
}

/// Whether one header cell says `Init`.
fn is_init_header(cell: &str) -> bool {
    cell.eq_ignore_ascii_case("init") || cell.eq_ignore_ascii_case("initiative")
}

/// Which columns the header names. The `Init` column is the one that passed the test.
fn columns_of(table: &Table, text: &str) -> Columns {
    let header = table.rows.first();
    let named = |names: &[&str]| -> Option<usize> {
        header?.cells.iter().find_map(|cell| {
            let text = cell_text(text, cell).trim();
            names
                .iter()
                .any(|name| text.eq_ignore_ascii_case(name))
                .then_some(cell.column)
        })
    };
    Columns {
        init: named(&["init", "initiative"]).unwrap_or(0),
        combatant: named(&["combatant", "name", "who"]),
        hp: named(&["hp", "hit points"]),
        conditions: named(&["conditions", "condition"]),
    }
}

/// The first cell of a row, which is where the turn marker lives (ruling 3).
fn first_cell<'a>(table: &'a Table, row: usize) -> Option<&'a crate::table::Cell> {
    table.rows.get(row)?.cells.first()
}

/// A cell's content as written. Public because a verb that rewrites a cell reads the
/// same span the core reads: one definition of "the cell's text", not two.
pub fn cell_text<'a>(text: &'a str, cell: &crate::table::Cell) -> &'a str {
    text.get(cell.start..cell.end).unwrap_or("")
}

/// How many bytes the marker at the start of `text[cell.start..]` occupies.
pub fn mark_len_in(text: &str, cell: &crate::table::Cell) -> Option<usize> {
    let rest = text.get(cell.start..cell.end)?;
    if !rest.starts_with(TURN_MARK) {
        return None;
    }
    Some(TURN_MARK.len_utf8() + usize::from(rest[TURN_MARK.len_utf8()..].starts_with(' ')))
}

/// The hit points a cell holds: `34` or `34/40` (ruling 6).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Hp {
    /// What the combatant is at now. Negative is a real number in the 2014 rules.
    pub current: i64,
    /// The maximum, when the cell carries one.
    pub max: Option<i64>,
}

/// Read an HP cell. `None` is a refusal: the verb never guesses a number out of prose.
pub fn read_hp(cell: &str) -> Option<Hp> {
    let cell = cell.trim();
    let (current, max) = match cell.split_once('/') {
        Some((a, b)) => (a.trim().parse().ok()?, Some(b.trim().parse().ok()?)),
        None => (cell.parse().ok()?, None),
    };
    Some(Hp { current, max })
}

/// The cell text for an HP reading: `34/40` when a maximum is known, `34` when not.
pub fn write_hp(hp: Hp) -> String {
    match hp.max {
        Some(max) => format!("{}/{}", hp.current, max),
        None => hp.current.to_string(),
    }
}

/// Whether a row reads as dead or dying: an HP cell at or below zero. A cell the mode
/// cannot read is not dimmed — the paint says only what the text says.
pub fn is_down(cell: &str) -> bool {
    read_hp(cell).is_some_and(|hp| hp.current <= 0)
}

/// One condition entry: a name, and the count of rounds left when the cell carries one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Condition {
    /// The condition as written, in the author's own spelling and case.
    pub name: String,
    /// Rounds left. `None` never ticks: most 2014 conditions have no duration, and the
    /// GM says when one ends.
    pub count: Option<i64>,
}

/// The conditions a cell holds, comma-separated (ruling 7).
///
/// An entry is a name with an optional trailing integer. Anything else — `stunned (until
/// Thane's turn)` — is a name with no count, so it survives the tick untouched rather than
/// being rewritten by a guess.
pub fn read_conditions(cell: &str) -> Vec<Condition> {
    cell.split(',')
        .map(str::trim)
        .filter(|entry| !entry.is_empty())
        .map(parse_condition)
        .collect()
}

/// Split one entry into its name and its trailing count.
fn parse_condition(entry: &str) -> Condition {
    match entry.rsplit_once(char::is_whitespace) {
        Some((name, tail)) if !name.is_empty() && tail.parse::<i64>().is_ok() => Condition {
            name: name.to_string(),
            count: Some(tail.parse().unwrap_or_default()),
        },
        _ => Condition {
            name: entry.to_string(),
            count: None,
        },
    }
}

/// The cell text for a list of conditions.
pub fn write_conditions(list: &[Condition]) -> String {
    list.iter()
        .map(|c| match c.count {
            Some(n) => format!("{} {}", c.name, n),
            None => c.name.clone(),
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// Set or clear one condition, by name, case-insensitively.
///
/// `count` of `None` clears the entry. The entry keeps the author's spelling when it
/// already exists, so `:condition Restrained 2` on a cell that says `restrained` does not
/// rename it behind the reader's back.
pub fn set_condition(cell: &str, name: &str, count: Option<i64>) -> String {
    let mut list = read_conditions(cell);
    let at = list.iter().position(|c| c.name.eq_ignore_ascii_case(name));
    match (at, count) {
        (Some(at), Some(count)) => list[at].count = Some(count),
        (Some(at), None) => {
            list.remove(at);
        }
        (None, Some(count)) => list.push(Condition {
            name: name.to_string(),
            count: Some(count),
        }),
        (None, None) => {}
    }
    write_conditions(&list)
}

/// Tick every counted condition down by one, dropping the ones that reach zero.
///
/// Returns the new cell text and how many entries changed, so a caller can tell a real
/// tick from a cell that held nothing to tick.
pub fn tick_conditions(cell: &str) -> (String, usize) {
    let list = read_conditions(cell);
    let kept: Vec<Condition> = list
        .iter()
        .filter_map(|c| match c.count {
            // A count of 1 means the condition is over: the entry leaves the cell.
            Some(n) if n <= 1 => None,
            Some(n) => Some(Condition {
                name: c.name.clone(),
                count: Some(n - 1),
            }),
            None => Some(c.clone()),
        })
        .collect();
    // Every counted entry changed, whether it went down or went away; an entry with no
    // count is left exactly as the author wrote it.
    let changed = list.iter().filter(|c| c.count.is_some()).count();
    (write_conditions(&kept), changed)
}

/// The note's round, as its `round:` property says (ruling 4).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Round {
    /// The note says nothing about the round.
    Missing,
    /// The round the note names.
    At(i64),
    /// The note writes `round:` with something that is not a number, quoted back so the
    /// reader can see what the mode refused to guess (EDGE-I8).
    Unreadable(String),
}

/// Read the round out of a note's frontmatter.
pub fn round(text: &str) -> Round {
    let Some(block) = frontmatter::block(text) else {
        return Round::Missing;
    };
    let Some(prop) = block.props.iter().find(|p| p.key == ROUND_KEY) else {
        return Round::Missing;
    };
    match prop.value.trim().parse::<i64>() {
        Ok(n) => Round::At(n),
        Err(_) => Round::Unreadable(prop.value.clone()),
    }
}

/// The edit that sets the note's round.
pub fn set_round(text: &str, round: i64) -> Result<Edit, String> {
    frontmatter::set_number(text, ROUND_KEY, &round.to_string())
}

/// The target a combatant cell names: the inside of a wikilink, or the plain text.
fn link_target(cell: &str) -> Option<&str> {
    let cell = cell.trim();
    if cell.is_empty() {
        return None;
    }
    if let Some(inner) = cell.strip_prefix("[[") {
        let inner = inner.strip_suffix("]]")?;
        // An alias keeps the note's own name; an anchor names a section, not a note.
        let target = inner.split('|').next().unwrap_or(inner);
        let target = target.split('#').next().unwrap_or(target);
        let target = target.trim();
        return (!target.is_empty()).then_some(target);
    }
    Some(cell)
}

/// Whether a line is the statblock embed `:inspect` owns.
pub fn is_statblock_line(line: &str) -> bool {
    let line = line.trim();
    let Some(inner) = line.strip_prefix("![[") else {
        return false;
    };
    let Some(inner) = inner.strip_suffix("]]") else {
        return false;
    };
    inner
        .rsplit_once('#')
        .is_some_and(|(_, anchor)| anchor == STATBLOCK)
}
#[cfg(test)]
mod tests {
    use super::*;

    /// A session note with one fight in it: the shape the ruling describes, in the order
    /// the GM put the rows.
    const NOTE: &str = "---\nsession: 12\n---\n## The Fight\n\n\
        | Pos | Combatant | Init | HP | Conditions |\n\
        | --- | --- | --- | --- | --- |\n\
        | 1 | [[thane]] | 18 | 34/40 | |\n\
        | 2 | [[morgoth]] | 12 | 110/110 | frightened 2 |\n\
        | 3 | [[ara]] | 9 | 22/28 | poisoned |\n";

    /// Apply the edits a verb answered with, in the order it answered them, which is the
    /// order the caller splices them in: highest offset first.
    fn apply(text: &str, edits: &[Edit]) -> String {
        let mut out = text.to_string();
        for (start, end, new) in edits {
            out.replace_range(*start..*end, new);
        }
        out
    }

    /// The body rows of the fixture's table, as row indices.
    fn body(fight: &Fight) -> Vec<usize> {
        fight.body_rows().collect()
    }

    /// The fixture's fight, found from a caret inside it.
    fn fight(text: &str) -> Fight {
        Fight::at(text, text.find("[[thane]]").unwrap()).expect("the fixture holds a fight")
    }

    /// Move the turn one step, the way the app does it: find the fight in the text as it
    /// stands, ask where the turn goes, apply the edits — and never reuse a range from a
    /// text that has since changed.
    fn step(text: &str, dir: Direction) -> String {
        step_at(text, "[[thane]]", dir)
    }

    /// [`step`] for a fixture whose caret sits somewhere else in the table.
    fn step_at(text: &str, probe: &str, dir: Direction) -> String {
        let fight = Fight::at(text, text.find(probe).unwrap()).expect("a fight");
        let from = fight.turn_row(text);
        let to = fight.next_row(from, dir).expect("a row");
        apply(text, &fight.move_turn(text, from, to).edits)
    }

    #[test]
    fn the_marks_name_the_turned_row_and_the_down_ones() {
        // Row indices are *buffer* rows, which is what the renderer indexes by. The
        // fixture's table starts on line 5: header 5, delimiter 6, body 7, 8, 9.
        let text = NOTE.replace("| 2 |", "| >2 |").replace("34/40", "0/40");
        let marks = marks(&text);
        assert_eq!(
            marks,
            vec![
                RowMark {
                    row: 7,
                    turn: false,
                    down: true
                },
                RowMark {
                    row: 8,
                    turn: true,
                    down: false
                },
                RowMark {
                    row: 9,
                    turn: false,
                    down: false
                },
            ]
        );
    }

    #[test]
    fn a_plain_table_gets_no_marks() {
        // The one-special-table rule, seen from the paint: no `Init` column, no bar.
        let text = "| Name | HP |\n| --- | --- |\n| thane | 0/40 |\n";
        assert_eq!(marks(text), vec![]);
    }

    #[test]
    fn a_mark_inside_the_hp_cell_does_not_hide_the_number() {
        // The first-column-HP corner: the paint reads the cell's *body*, so the mark in
        // front of `0/40` neither breaks the reading nor fakes the down state.
        let marked = "| HP | Init |\n| --- | --- |\n| >0/40 | 18 |\n";
        assert_eq!(
            marks(marked),
            vec![RowMark {
                row: 2,
                turn: true,
                down: true
            }]
        );
        let unmarked = "| HP | Init |\n| --- | --- |\n| 0/40 | 18 |\n";
        assert_eq!(
            marks(unmarked),
            vec![RowMark {
                row: 2,
                turn: false,
                down: true
            }]
        );
    }

    #[test]
    fn a_table_without_an_init_column_is_no_ones_fight() {
        let text = "| Who | What | Amount |\n| --- | --- | --- |\n| Thane | axe | 14 |\n";
        assert!(Fight::at(text, text.find("axe").unwrap()).is_none());
    }

    #[test]
    fn the_caret_anywhere_in_the_table_is_the_table_in_hand() {
        // Header, delimiter and body rows all name the same fight: the verbs read the
        // marked row, not the caret's row (EDGE-I2).
        for probe in ["| Pos |", "| --- |", "[[ara]]"] {
            let at = NOTE.find(probe).unwrap();
            assert!(Fight::at(NOTE, at).is_some(), "{probe}");
        }
        // And a caret outside every table is in no fight.
        assert!(Fight::at(NOTE, NOTE.find("The Fight").unwrap()).is_none());
    }

    #[test]
    fn the_columns_are_found_by_header_name() {
        let fight = fight(NOTE);
        assert_eq!(fight.columns.init, 2);
        assert_eq!(fight.columns.combatant, Some(1));
        assert_eq!(fight.columns.hp, Some(3));
        assert_eq!(fight.columns.conditions, Some(4));
        // A table that names no HP column has no HP verb rather than a guessed one.
        let text = "| Init | Combatant |\n| --- | --- |\n| 18 | Thane |\n";
        let plain = Fight::at(text, text.find("Thane").unwrap()).unwrap();
        assert_eq!(plain.columns.hp, None);
    }

    #[test]
    fn a_fight_starts_with_no_turn_and_the_first_key_picks_the_first_row() {
        let fight = fight(NOTE);
        assert_eq!(fight.turn_row(NOTE), None);
        let text = step(NOTE, Direction::Next);
        assert!(text.contains("| >1 | [[thane]] |"), "{text}");
        assert!(!text.contains("| >2 |"), "only one marker is ever true");
    }

    #[test]
    fn the_turn_walks_the_rows_and_wraps_at_the_end() {
        let rows = body(&fight(NOTE));
        let one = step(NOTE, Direction::Next);
        assert_eq!(fight(&one).turn_row(&one), Some(rows[0]), "{one}");
        let two = step(&one, Direction::Next);
        assert_eq!(fight(&two).turn_row(&two), Some(rows[1]), "{two}");
        let three = step(&two, Direction::Next);
        assert_eq!(fight(&three).turn_row(&three), Some(rows[2]), "{three}");
        // Past the last row comes back to the first: the turn walks a ring.
        let four = step(&three, Direction::Next);
        assert_eq!(fight(&four).turn_row(&four), Some(rows[0]), "{four}");
        // And `[t` from the first row lands on the last.
        let back = step(&four, Direction::Previous);
        assert_eq!(fight(&back).turn_row(&back), Some(rows[2]), "{back}");
    }

    #[test]
    fn moving_the_turn_clears_every_marker() {
        // Two markers: typed by hand, or left by a merge. Not a vote (EDGE-I5).
        let text = NOTE.replace("| 1 |", "| >1 |").replace("| 3 |", "| >3 |");
        let out = step(&text, Direction::Next);
        assert_eq!(out.matches('>').count(), 1, "{out}");
        let rows = body(&fight(NOTE));
        assert_eq!(fight(&out).turn_row(&out), Some(rows[1]), "{out}");
    }

    #[test]
    fn the_move_ticks_the_conditions_of_the_row_left_behind() {
        // Walk to the row that *has* a counted condition, then walk off it.
        let one = step(NOTE, Direction::Next);
        let text = step(&one, Direction::Next);
        let out = step(&text, Direction::Next);
        // The row the turn left ticks; the row it entered does not. Asserting *which*
        // counter changed is the whole point — "a count went down" passes for the bug.
        assert!(
            out.contains("| 2 | [[morgoth]] | 12 | 110/110 | frightened 1 |"),
            "{out}"
        );
        assert!(
            out.contains("| >3 | [[ara]] | 9 | 22/28 | poisoned |"),
            "{out}"
        );
        assert!(out.contains("| 1 | [[thane]] | 18 | 34/40 | |"), "{out}");
    }

    #[test]
    fn a_count_at_one_leaves_the_cell_and_an_uncounted_entry_stays_as_written() {
        let (out, changed) =
            tick_conditions("frightened 1, poisoned, stunned (until Thane's turn)");
        assert_eq!(out, "poisoned, stunned (until Thane's turn)");
        assert_eq!(changed, 1);
        // Nothing counted: nothing changed, and the move reports no tick.
        let (same, changed) = tick_conditions("poisoned");
        assert_eq!(same, "poisoned");
        assert_eq!(changed, 0);
    }

    #[test]
    fn a_turn_moved_off_a_conditions_cell_ticks_without_doubling_the_mark() {
        // The corner where the Conditions column *is* the first column: the mark and the
        // conditions share one cell, so the tick must read the cell after the mark.
        let text = "| Conditions | Init |\n| --- | --- |\n| frightened 2 | 18 |\n| prone | 12 |\n";
        let one = step_at(text, "frightened", Direction::Next);
        let out = step_at(&one, "frightened", Direction::Next);
        assert_eq!(out.matches('>').count(), 1, "{out}");
        assert!(out.contains("| frightened 1 | 18 |"), "{out}");
        assert!(out.contains("| >prone | 12 |"), "{out}");
    }

    #[test]
    fn hp_reads_both_spellings_and_refuses_prose() {
        assert_eq!(
            read_hp("34"),
            Some(Hp {
                current: 34,
                max: None
            })
        );
        assert_eq!(
            read_hp(" 34 / 40 "),
            Some(Hp {
                current: 34,
                max: Some(40)
            })
        );
        assert_eq!(read_hp("mostly fine"), None);
        assert_eq!(read_hp(""), None);
        assert_eq!(
            write_hp(Hp {
                current: 7,
                max: Some(40)
            }),
            "7/40"
        );
        assert_eq!(
            write_hp(Hp {
                current: 7,
                max: None
            }),
            "7"
        );
    }

    #[test]
    fn a_row_at_zero_or_below_reads_as_down_and_an_unreadable_cell_does_not() {
        assert!(is_down("0/40"));
        assert!(is_down("-3"));
        assert!(!is_down("1/40"));
        // A cell the mode cannot read is not dimmed: the paint says only what the text says.
        assert!(!is_down("unknown"));
    }

    #[test]
    fn a_condition_is_set_replaced_or_cleared_by_name() {
        assert_eq!(set_condition("", "restrained", Some(2)), "restrained 2");
        assert_eq!(
            set_condition("poisoned, restrained 2", "Restrained", Some(4)),
            "poisoned, restrained 4",
            "an existing entry keeps the author's spelling"
        );
        assert_eq!(
            set_condition("poisoned, restrained 2", "restrained", None),
            "poisoned"
        );
        assert_eq!(set_condition("poisoned", "prone", None), "poisoned");
    }

    #[test]
    fn inspect_writes_one_statblock_line_under_the_table() {
        let fight = fight(NOTE);
        let rows = body(&fight);
        let line = fight.statblock_line(NOTE, rows[1]).unwrap();
        assert_eq!(line, "![[morgoth#statblock]]");
        let out = apply(NOTE, &[fight.statblock_edit(NOTE, &line)]);
        assert!(
            out.contains("| 3 | [[ara]] | 9 | 22/28 | poisoned |\n![[morgoth#statblock]]\n"),
            "{out}"
        );
    }

    #[test]
    fn inspecting_another_combatant_rewrites_the_line_rather_than_stacking() {
        let fight = fight(NOTE);
        let rows = body(&fight);
        let first = fight.statblock_edit(NOTE, &fight.statblock_line(NOTE, rows[1]).unwrap());
        let text = apply(NOTE, &[first]);
        let again = fight.statblock_edit(&text, &fight.statblock_line(&text, rows[2]).unwrap());
        let out = apply(&text, &[again]);
        assert_eq!(out.matches("statblock").count(), 1, "{out}");
        assert!(out.contains("![[ara#statblock]]"), "{out}");
    }

    #[test]
    fn a_combatant_cell_of_plain_text_still_names_a_statblock() {
        let text = "| Init | Combatant |\n| --- | --- |\n| 18 | Thane |\n";
        let fight = Fight::at(text, text.find("Thane").unwrap()).unwrap();
        let row = fight.body_rows().next().unwrap();
        assert_eq!(
            fight.statblock_line(text, row).unwrap(),
            "![[Thane#statblock]]"
        );
    }

    #[test]
    fn the_round_is_the_notes_round_property() {
        assert_eq!(round(NOTE), Round::Missing);
        assert_eq!(round("---\nround: 3\n---\nbody\n"), Round::At(3));
        assert_eq!(
            round("---\nround: late\n---\nbody\n"),
            Round::Unreadable("late".to_string())
        );
    }

    #[test]
    fn a_mark_inside_the_hp_cell_is_not_part_of_the_number() {
        // The corner where the HP column *is* the first column.
        let text = "| HP | Init |\n| --- | --- |\n| 34/40 | 18 |\n";
        let fight = Fight::at(text, text.find("34/40").unwrap()).unwrap();
        let row = fight.body_rows().next().unwrap();
        let marked = apply(text, &fight.move_turn(text, None, row).edits);
        // Re-found against the text the mark went into: the ranges belong to that text.
        let again = Fight::at(&marked, marked.find("34/40").unwrap()).unwrap();
        assert_eq!(again.cell_body(&marked, row, again.columns.hp), "34/40");
        assert_eq!(again.cell(&marked, row, again.columns.hp), ">34/40");
    }

    #[test]
    fn the_edits_are_answered_highest_offset_first() {
        // So a caller can splice them in order without any later range drifting.
        let marked = step(NOTE, Direction::Next);
        let rows = body(&fight(NOTE));
        let here = fight(&marked);
        let move_ = here.move_turn(&marked, here.turn_row(&marked), rows[2]);
        let starts: Vec<usize> = move_.edits.iter().map(|(start, _, _)| *start).collect();
        assert!(starts.windows(2).all(|w| w[0] >= w[1]), "{starts:?}");
    }
}
