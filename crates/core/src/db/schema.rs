//! The shape of the vault index, and the one path that brings an existing DB to it.
//!
//! The DB is a **cache**: the notes are the source of truth, so a schema this
//! build does not recognise is rebuilt rather than migrated, and deleting
//! `.shale/shale.db` is always a valid answer to a broken index. That is what makes
//! the version check a guard instead of a migration framework: an older index is
//! dropped and filled again from the notes, and only a **newer** one — whose rows
//! this build would misunderstand — is refused out loud.
//!
//! Timestamps are **unix epoch seconds** in an `INTEGER`. SQLite renders them with
//! `datetime(col, 'unixepoch')`, they sort and subtract correctly, and it keeps
//! `shale-core` free of a date library for a column nothing in the editor reads.

use anyhow::{Context as _, Result};
use rusqlite::Connection;

/// The shape this build of Shale expects, stored in the DB's own
/// `user_version` so an older or newer file says which it is.
///
/// Bumped by adding a new `SCHEMA_V{n}` constant without touching the earlier ones:
/// an index at an older version is dropped and rebuilt by [`apply`], never migrated.
pub const SCHEMA_VERSION: i64 = 7;

/// v1: the tables roadmap P1.2 lists.
///
/// `events` gains an `id` rowid the roadmap's sketch does not mention: the
/// scrubber and anything that reads the log back needs a stable order within the
/// second its rows were stamped, and an append-only table is exactly the case a
/// rowid is good at.
///
/// Kept after being superseded so the test that an older index is rebuilt has a
/// real v1 to build rather than a sketch of one; nothing at runtime needs it.
#[cfg(test)]
pub(crate) const SCHEMA_V1: &str = r#"
CREATE TABLE IF NOT EXISTS notes (
    path             TEXT    PRIMARY KEY,
    created_at       INTEGER NOT NULL,
    modified_at      INTEGER NOT NULL,
    word_count       INTEGER NOT NULL DEFAULT 0,
    created_by       TEXT    NOT NULL DEFAULT '',
    last_modified_by TEXT    NOT NULL DEFAULT '',
    open_count       INTEGER NOT NULL DEFAULT 0,
    edit_count       INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS tags (
    note TEXT NOT NULL,
    tag  TEXT NOT NULL,
    PRIMARY KEY (note, tag)
);
CREATE INDEX IF NOT EXISTS tags_tag ON tags (tag);

CREATE TABLE IF NOT EXISTS links (
    source       TEXT    NOT NULL,
    target       TEXT    NOT NULL,
    first_seen_at INTEGER NOT NULL,
    last_seen_at  INTEGER NOT NULL,
    PRIMARY KEY (source, target)
);
CREATE INDEX IF NOT EXISTS links_target ON links (target);

CREATE TABLE IF NOT EXISTS events (
    id         INTEGER PRIMARY KEY,
    note       TEXT    NOT NULL,
    kind       TEXT    NOT NULL,
    at         INTEGER NOT NULL,
    provenance TEXT    NOT NULL,
    detail     TEXT    NOT NULL DEFAULT '',
    line_start INTEGER,
    line_end   INTEGER
);
CREATE INDEX IF NOT EXISTS events_note_at ON events (note, at);

CREATE TABLE IF NOT EXISTS marks (
    name       TEXT    PRIMARY KEY,
    path       TEXT    NOT NULL,
    position   INTEGER NOT NULL,
    label      TEXT    NOT NULL DEFAULT '',
    created_at INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS edges (
    src  TEXT NOT NULL,
    kind TEXT NOT NULL,
    dst  TEXT NOT NULL,
    PRIMARY KEY (src, kind, dst)
);
CREATE INDEX IF NOT EXISTS edges_dst ON edges (dst, kind);
"#;

/// v2: v1 plus the two columns the indexer needs and the roadmap's sketch implies
/// but does not name.
///
/// `notes.size` is the byte size of the note when it was indexed. The roadmap
/// records created/modified "from `watch::Stamp`", and a stamp is a size *and* an
/// mtime: without the size, an edit that lands in the same second the note was
/// last indexed is invisible to the startup reconciliation, because the two
/// `modified_at` values match.
///
/// `links.target_kind` is the roadmap's own `target_kind` (note, attachment or
/// ghost). `links` is the body's wiki-links (what `first_seen_at` powers link-age
/// colouring with); `edges` is the typed layer, where a frontmatter link property
/// and a body wikilink are different `kind`s. Display inverses live in the
/// edge-type registry, never here — one directed row per fact.
///
/// Kept after being superseded so the rebuild test has a real v2 to build against;
/// nothing at runtime needs it.
#[cfg(test)]
pub(crate) const SCHEMA_V2: &str = r#"
CREATE TABLE IF NOT EXISTS notes (
    path             TEXT    PRIMARY KEY,
    created_at       INTEGER NOT NULL,
    modified_at      INTEGER NOT NULL,
    size             INTEGER NOT NULL DEFAULT 0,
    word_count       INTEGER NOT NULL DEFAULT 0,
    created_by       TEXT    NOT NULL DEFAULT '',
    last_modified_by TEXT    NOT NULL DEFAULT '',
    open_count       INTEGER NOT NULL DEFAULT 0,
    edit_count       INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS tags (
    note TEXT NOT NULL,
    tag  TEXT NOT NULL,
    PRIMARY KEY (note, tag)
);
CREATE INDEX IF NOT EXISTS tags_tag ON tags (tag);

CREATE TABLE IF NOT EXISTS links (
    source       TEXT    NOT NULL,
    target       TEXT    NOT NULL,
    target_kind TEXT NOT NULL DEFAULT 'note',
    first_seen_at INTEGER NOT NULL,
    last_seen_at  INTEGER NOT NULL,
    PRIMARY KEY (source, target, target_kind)
);
CREATE INDEX IF NOT EXISTS links_target ON links (target);

CREATE TABLE IF NOT EXISTS events (
    id         INTEGER PRIMARY KEY,
    note       TEXT    NOT NULL,
    kind       TEXT    NOT NULL,
    at         INTEGER NOT NULL,
    provenance TEXT    NOT NULL,
    detail     TEXT    NOT NULL DEFAULT '',
    line_start INTEGER,
    line_end   INTEGER
);
CREATE INDEX IF NOT EXISTS events_note_at ON events (note, at);

CREATE TABLE IF NOT EXISTS marks (
    name       TEXT    PRIMARY KEY,
    path       TEXT    NOT NULL,
    position   INTEGER NOT NULL,
    label      TEXT    NOT NULL DEFAULT '',
    created_at INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS edges (
    src  TEXT NOT NULL,
    kind TEXT NOT NULL,
    dst  TEXT NOT NULL,
    PRIMARY KEY (src, kind, dst)
);
CREATE INDEX IF NOT EXISTS edges_dst ON edges (dst, kind);
"#;

/// v3: v2 plus the properties table the whole query story was priced against
/// (`properties-plan.md` §2). Written as v2 with one table added rather than as a
/// migration, because that is what it is: an index at v2 is dropped and rebuilt.
///
/// `props` is the record of what the author wrote, one row per **value**: a scalar
/// is one row with `ordinal` NULL, a list is one row per item with `ordinal`
/// 0-based. There is no primary key, deliberately — a key may legitimately appear
/// twice in one block (EDGE-8) and both rows must survive. That is also what makes a
/// duplicate findable without a column for it: ordinals restart per occurrence, so
/// `COUNT(*) > COUNT(DISTINCT COALESCE(ordinal, -1))` for a note and key is the
/// signature.
///
/// `kind` is per value rather than per key so that a key whose values disagree stays
/// visible as a disagreement (`GROUP BY key, kind`) instead of being silently cast
/// into agreement. `value` holds the authored text, with the one exception the plan
/// rules in: a key the vault *declares* numeric stores a bare `n/m` as its decimal
/// (EDGE-17), because a `cr <= 5` query that silently drops every CR ¼ monster is
/// worse than a census that says so. The note on disk keeps what the author wrote —
/// the index is a query surface, and the editing surface reads the buffer.
///
/// Kept after being superseded so the rebuild test has a real v3 to build against;
/// nothing at runtime needs it.
#[cfg(test)]
pub(crate) const SCHEMA_V3: &str = r#"
CREATE TABLE IF NOT EXISTS notes (
    path             TEXT    PRIMARY KEY,
    created_at       INTEGER NOT NULL,
    modified_at      INTEGER NOT NULL,
    size             INTEGER NOT NULL DEFAULT 0,
    word_count       INTEGER NOT NULL DEFAULT 0,
    created_by       TEXT    NOT NULL DEFAULT '',
    last_modified_by TEXT    NOT NULL DEFAULT '',
    open_count       INTEGER NOT NULL DEFAULT 0,
    edit_count       INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS tags (
    note TEXT NOT NULL,
    tag  TEXT NOT NULL,
    PRIMARY KEY (note, tag)
);
CREATE INDEX IF NOT EXISTS tags_tag ON tags (tag);

CREATE TABLE IF NOT EXISTS links (
    source       TEXT    NOT NULL,
    target       TEXT    NOT NULL,
    target_kind TEXT NOT NULL DEFAULT 'note',
    first_seen_at INTEGER NOT NULL,
    last_seen_at  INTEGER NOT NULL,
    PRIMARY KEY (source, target, target_kind)
);
CREATE INDEX IF NOT EXISTS links_target ON links (target);

CREATE TABLE IF NOT EXISTS events (
    id         INTEGER PRIMARY KEY,
    note       TEXT    NOT NULL,
    kind       TEXT    NOT NULL,
    at         INTEGER NOT NULL,
    provenance TEXT    NOT NULL,
    detail     TEXT    NOT NULL DEFAULT '',
    line_start INTEGER,
    line_end   INTEGER
);
CREATE INDEX IF NOT EXISTS events_note_at ON events (note, at);

CREATE TABLE IF NOT EXISTS marks (
    name       TEXT    PRIMARY KEY,
    path       TEXT    NOT NULL,
    position   INTEGER NOT NULL,
    label      TEXT    NOT NULL DEFAULT '',
    created_at INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS edges (
    src  TEXT NOT NULL,
    kind TEXT NOT NULL,
    dst  TEXT NOT NULL,
    PRIMARY KEY (src, kind, dst)
);
CREATE INDEX IF NOT EXISTS edges_dst ON edges (dst, kind);

CREATE TABLE IF NOT EXISTS props (
    note    TEXT    NOT NULL,
    key     TEXT    NOT NULL,
    ordinal INTEGER,
    value   TEXT    NOT NULL,
    kind    TEXT    NOT NULL
);
-- `key` for the query story and the `prop:` operator, `note` for the
-- delete-then-insert that re-indexes one note. EDGE-29: both are required.
CREATE INDEX IF NOT EXISTS props_key  ON props (key, kind);
CREATE INDEX IF NOT EXISTS props_note ON props (note);
"#;

/// v4: v3 plus the sections table the query story was priced against
/// (`headings-plan.md`). Written as v3 with one table added rather than as a
/// migration, because that is what it is: an index at v3 is dropped and rebuilt.
///
/// `headings` is **derived, never authored**: one row per ATX heading the parser
/// styles, written in the note's own indexing pass and dropped and rewritten with
/// it. Nothing in the buffer claims "this is a section", so nothing here can be
/// lied to — and because the rows come from the same scan the fold and the text
/// object read, a query groups by the sections the editor folds (ruling 46).
///
/// `line` is the **0-based line index**: the basis `events.line_start` uses and
/// `transclude::heading_row` returns, so a row can drive a reveal with no
/// translation (ruling 48). An off-by-one here is invisible until someone jumps to
/// the wrong section, which is why it is written down rather than inferred.
///
/// `text` is the heading as written — markers stripped, inline markdown intact:
/// `The *Fall* of Zhent`, not `The Fall`. Concealment is a view decision and the
/// index stores claims (ruling 47). The anchor matcher compares against this,
/// case-insensitively, so an anchor into a formatted heading is written with its
/// formatting; that is what it does today, and the door to changing it is a second
/// column rather than a rewrite (question B, closed as "leave it").
///
/// `depth` is the marker count, 1 to 6; seven hashes is prose. The primary key is
/// `(note, line)`, not `(note, text)`: a note may name two sections the same way
/// and both are real (EDGE-6). Kept only so a test can hand Shale an index at v4 and
/// watch it rebuild; nothing at runtime needs it.
#[cfg(test)]
pub(crate) const SCHEMA_V4: &str = r#"
CREATE TABLE IF NOT EXISTS notes (
    path             TEXT    PRIMARY KEY,
    created_at       INTEGER NOT NULL,
    modified_at      INTEGER NOT NULL,
    size             INTEGER NOT NULL DEFAULT 0,
    word_count       INTEGER NOT NULL DEFAULT 0,
    created_by       TEXT    NOT NULL DEFAULT '',
    last_modified_by TEXT    NOT NULL DEFAULT '',
    open_count       INTEGER NOT NULL DEFAULT 0,
    edit_count       INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS tags (
    note TEXT NOT NULL,
    tag  TEXT NOT NULL,
    PRIMARY KEY (note, tag)
);
CREATE INDEX IF NOT EXISTS tags_tag ON tags (tag);

CREATE TABLE IF NOT EXISTS links (
    source       TEXT    NOT NULL,
    target       TEXT    NOT NULL,
    target_kind TEXT NOT NULL DEFAULT 'note',
    first_seen_at INTEGER NOT NULL,
    last_seen_at  INTEGER NOT NULL,
    PRIMARY KEY (source, target, target_kind)
);
CREATE INDEX IF NOT EXISTS links_target ON links (target);

CREATE TABLE IF NOT EXISTS events (
    id         INTEGER PRIMARY KEY,
    note       TEXT    NOT NULL,
    kind       TEXT    NOT NULL,
    at         INTEGER NOT NULL,
    provenance TEXT    NOT NULL,
    detail     TEXT    NOT NULL DEFAULT '',
    line_start INTEGER,
    line_end   INTEGER
);
CREATE INDEX IF NOT EXISTS events_note_at ON events (note, at);

CREATE TABLE IF NOT EXISTS marks (
    name       TEXT    PRIMARY KEY,
    path       TEXT    NOT NULL,
    position   INTEGER NOT NULL,
    label      TEXT    NOT NULL DEFAULT '',
    created_at INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS edges (
    src  TEXT NOT NULL,
    kind TEXT NOT NULL,
    dst  TEXT NOT NULL,
    PRIMARY KEY (src, kind, dst)
);
CREATE INDEX IF NOT EXISTS edges_dst ON edges (dst, kind);

CREATE TABLE IF NOT EXISTS props (
    note    TEXT    NOT NULL,
    key     TEXT    NOT NULL,
    ordinal INTEGER,
    value   TEXT    NOT NULL,
    kind    TEXT    NOT NULL
);
-- `key` for the query story and the `prop:` operator, `note` for the
-- delete-then-insert that re-indexes one note. EDGE-29: both are required.
CREATE INDEX IF NOT EXISTS props_key  ON props (key, kind);
CREATE INDEX IF NOT EXISTS props_note ON props (note);
CREATE TABLE IF NOT EXISTS headings (
    note  TEXT    NOT NULL,
    line  INTEGER NOT NULL,
    text  TEXT    NOT NULL DEFAULT '',
    depth INTEGER NOT NULL,
    PRIMARY KEY (note, line)
);
-- `headings_text` is what a vault-wide "which notes have a section called X"
-- reads; `note` is covered by the primary key's own prefix.
CREATE INDEX IF NOT EXISTS headings_text ON headings (text);
"#;

/// v5 (P4.9 M2): v4 plus the block ids the notes carry.
///
/// A `^abc123` is a claim a note makes about one of its own parts, and the index is
/// the only place a vault-wide question about those claims can be asked: the
/// `:block-id` command asks "is this id taken?" before it writes one, `:blocks`
/// lists them, and a `.shq` can group the vault by them.
///
/// `line` is the **first line of the block**, 0-based — the same basis `headings.line`
/// uses and every reveal reads (ruling 47: store what a reader types, let the parser
/// recompute the rest). The block's extent is deliberately *not* stored: the scan that
/// produced the id can produce its range again, and a second column would be a second
/// answer to keep in step.
///
/// Kept after being superseded so the rebuild test has a real v5 to build against;
/// nothing at runtime needs it.
#[cfg(test)]
pub(crate) const SCHEMA_V5: &str = r#"
CREATE TABLE IF NOT EXISTS notes (
    path             TEXT    PRIMARY KEY,
    created_at       INTEGER NOT NULL,
    modified_at      INTEGER NOT NULL,
    size             INTEGER NOT NULL DEFAULT 0,
    word_count       INTEGER NOT NULL DEFAULT 0,
    created_by       TEXT    NOT NULL DEFAULT '',
    last_modified_by TEXT    NOT NULL DEFAULT '',
    open_count       INTEGER NOT NULL DEFAULT 0,
    edit_count       INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS tags (
    note TEXT NOT NULL,
    tag  TEXT NOT NULL,
    PRIMARY KEY (note, tag)
);
CREATE INDEX IF NOT EXISTS tags_tag ON tags (tag);

CREATE TABLE IF NOT EXISTS links (
    source       TEXT    NOT NULL,
    target       TEXT    NOT NULL,
    target_kind TEXT NOT NULL DEFAULT 'note',
    first_seen_at INTEGER NOT NULL,
    last_seen_at  INTEGER NOT NULL,
    PRIMARY KEY (source, target, target_kind)
);
CREATE INDEX IF NOT EXISTS links_target ON links (target);

CREATE TABLE IF NOT EXISTS events (
    id         INTEGER PRIMARY KEY,
    note       TEXT    NOT NULL,
    kind       TEXT    NOT NULL,
    at         INTEGER NOT NULL,
    provenance TEXT    NOT NULL,
    detail     TEXT    NOT NULL DEFAULT '',
    line_start INTEGER,
    line_end   INTEGER
);
CREATE INDEX IF NOT EXISTS events_note_at ON events (note, at);

CREATE TABLE IF NOT EXISTS marks (
    name       TEXT    PRIMARY KEY,
    path       TEXT    NOT NULL,
    position   INTEGER NOT NULL,
    label      TEXT    NOT NULL DEFAULT '',
    created_at INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS edges (
    src  TEXT NOT NULL,
    kind TEXT NOT NULL,
    dst  TEXT NOT NULL,
    PRIMARY KEY (src, kind, dst)
);
CREATE INDEX IF NOT EXISTS edges_dst ON edges (dst, kind);

CREATE TABLE IF NOT EXISTS props (
    note    TEXT    NOT NULL,
    key     TEXT    NOT NULL,
    ordinal INTEGER,
    value   TEXT    NOT NULL,
    kind    TEXT    NOT NULL
);
-- `key` for the query story and the `prop:` operator, `note` for the
-- delete-then-insert that re-indexes one note. EDGE-29: both are required.
CREATE INDEX IF NOT EXISTS props_key  ON props (key, kind);
CREATE INDEX IF NOT EXISTS props_note ON props (note);
CREATE TABLE IF NOT EXISTS headings (
    note  TEXT    NOT NULL,
    line  INTEGER NOT NULL,
    text  TEXT    NOT NULL DEFAULT '',
    depth INTEGER NOT NULL,
    PRIMARY KEY (note, line)
);
-- `headings_text` is what a vault-wide "which notes have a section called X"
-- reads; `note` is covered by the primary key's own prefix.
CREATE INDEX IF NOT EXISTS headings_text ON headings (text);

CREATE TABLE IF NOT EXISTS blocks (
    note TEXT    NOT NULL,
    id   TEXT    NOT NULL,
    line INTEGER NOT NULL
);
-- `blocks_id` is the collision check and the "where is this id" question;
-- `blocks_note` is the delete-then-insert that re-indexes one note.
CREATE INDEX IF NOT EXISTS blocks_id   ON blocks (id);
CREATE INDEX IF NOT EXISTS blocks_note ON blocks (note);
"#;

/// v6 (P4.13 M3): `links` gains the **line** the link sits on.
///
/// "Which notes link this one, and where" is the question the sidebar's Links-to-here
/// view answers, and a row without a line can only open a note at its top. The row's
/// identity is unchanged: one row per (source, target, kind), so a note that links the
/// same target three times is still **one** link, and the line stored is the first one,
/// which is where a jump lands. Listing every occurrence is a later question, parked in
/// `sidebar-plan.md`.
///
/// `NOT NULL` with no default: every writer is this crate's own, and a row that forgot
/// its line would answer the one question the column exists to answer with a lie.
///
/// v7: the `rolls` table (roadmap P7.2). One row per **rolled** `!r` line — the
/// annotation in the file is the truth and this table is its cache, refilled from the
/// notes on every re-index, so "every nat 1 this campaign" survives a deleted
/// `shale.db` at the cost of the exact second (the rebuilt row carries the note's
/// mtime; only the live row written at roll time knows the clock).
const SCHEMA_V7: &str = r#"
CREATE TABLE IF NOT EXISTS notes (
    path             TEXT    PRIMARY KEY,
    created_at       INTEGER NOT NULL,
    modified_at      INTEGER NOT NULL,
    size             INTEGER NOT NULL DEFAULT 0,
    word_count       INTEGER NOT NULL DEFAULT 0,
    created_by       TEXT    NOT NULL DEFAULT '',
    last_modified_by TEXT    NOT NULL DEFAULT '',
    open_count       INTEGER NOT NULL DEFAULT 0,
    edit_count       INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS tags (
    note TEXT NOT NULL,
    tag  TEXT NOT NULL,
    PRIMARY KEY (note, tag)
);
CREATE INDEX IF NOT EXISTS tags_tag ON tags (tag);

CREATE TABLE IF NOT EXISTS links (
    source       TEXT    NOT NULL,
    target       TEXT    NOT NULL,
    target_kind TEXT NOT NULL DEFAULT 'note',
    first_seen_at INTEGER NOT NULL,
    last_seen_at  INTEGER NOT NULL,
    line        INTEGER NOT NULL,
    PRIMARY KEY (source, target, target_kind)
);
CREATE INDEX IF NOT EXISTS links_target ON links (target);

CREATE TABLE IF NOT EXISTS events (
    id         INTEGER PRIMARY KEY,
    note       TEXT    NOT NULL,
    kind       TEXT    NOT NULL,
    at         INTEGER NOT NULL,
    provenance TEXT    NOT NULL,
    detail     TEXT    NOT NULL DEFAULT '',
    line_start INTEGER,
    line_end   INTEGER
);
CREATE INDEX IF NOT EXISTS events_note_at ON events (note, at);

CREATE TABLE IF NOT EXISTS marks (
    name       TEXT    PRIMARY KEY,
    path       TEXT    NOT NULL,
    position   INTEGER NOT NULL,
    label      TEXT    NOT NULL DEFAULT '',
    created_at INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS edges (
    src  TEXT NOT NULL,
    kind TEXT NOT NULL,
    dst  TEXT NOT NULL,
    PRIMARY KEY (src, kind, dst)
);
CREATE INDEX IF NOT EXISTS edges_dst ON edges (dst, kind);

CREATE TABLE IF NOT EXISTS props (
    note    TEXT    NOT NULL,
    key     TEXT    NOT NULL,
    ordinal INTEGER,
    value   TEXT    NOT NULL,
    kind    TEXT    NOT NULL
);
-- `key` for the query story and the `prop:` operator, `note` for the
-- delete-then-insert that re-indexes one note. EDGE-29: both are required.
CREATE INDEX IF NOT EXISTS props_key  ON props (key, kind);
CREATE INDEX IF NOT EXISTS props_note ON props (note);
CREATE TABLE IF NOT EXISTS headings (
    note  TEXT    NOT NULL,
    line  INTEGER NOT NULL,
    text  TEXT    NOT NULL DEFAULT '',
    depth INTEGER NOT NULL,
    PRIMARY KEY (note, line)
);
-- `headings_text` is what a vault-wide "which notes have a section called X"
-- reads; `note` is covered by the primary key's own prefix.
CREATE INDEX IF NOT EXISTS headings_text ON headings (text);

CREATE TABLE IF NOT EXISTS blocks (
    note TEXT    NOT NULL,
    id   TEXT    NOT NULL,
    line INTEGER NOT NULL
);
-- `blocks_id` is the collision check and the "where is this id" question;
-- `blocks_note` is the delete-then-insert that re-indexes one note.
CREATE INDEX IF NOT EXISTS blocks_id   ON blocks (id);
CREATE INDEX IF NOT EXISTS blocks_note ON blocks (note);

CREATE TABLE IF NOT EXISTS rolls (
    note  TEXT    NOT NULL,
    expr  TEXT    NOT NULL,
    total INTEGER NOT NULL,
    dice  TEXT    NOT NULL DEFAULT '',
    ts    INTEGER NOT NULL
);
-- `rolls_note` is the delete-then-insert that re-indexes one note's rolls;
-- `rolls_ts` is the campaign's roll history read in order.
CREATE INDEX IF NOT EXISTS rolls_note ON rolls (note);
CREATE INDEX IF NOT EXISTS rolls_ts   ON rolls (ts);
"#;

/// The tables each superseded version created, so an index at an older version can
/// be dropped rather than migrated. Every name here is this crate's own constant.
const SUPERSEDED_TABLES: [&str; 10] = [
    "notes", "tags", "links", "events", "marks", "edges", "props", "headings", "blocks", "rolls",
];

/// Bring `conn` to [`SCHEMA_VERSION`].
///
/// Every statement is `IF NOT EXISTS`, so this is safe to run against a database
/// that already holds the tables — which is the normal case, since `Db::open` runs
/// it on every launch.
///
/// An index at an **older** version is dropped and rebuilt. That is not laziness: a
/// migration framework exists to protect data nothing else has, and this index is a
/// cache the notes can always rebuild, so the honest answer to a shape this build
/// does not recognise is to start the cache again. A **newer** version is refused,
/// because rebuilding there would throw away rows the newer Shale expects.
pub(crate) fn apply(conn: &Connection) -> Result<()> {
    let version: i64 = conn
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .context("could not read the vault index's schema version")?;
    if version == SCHEMA_VERSION {
        return Ok(());
    }
    if version > SCHEMA_VERSION {
        // Written by a newer Shale. Rebuilding would throw away the index that
        // newer Shale expects, so refuse and let the caller say so.
        anyhow::bail!(
            "the vault index is schema {version}, which is newer than this Shale's {SCHEMA_VERSION}"
        );
    }
    if version > 0 {
        for table in SUPERSEDED_TABLES {
            // The names are this crate's constants, never anything read from a file
            // or typed by a user, so there is nothing to parameterise.
            conn.execute_batch(&format!("DROP TABLE IF EXISTS {table};"))
                .with_context(|| format!("could not drop the superseded {table} table"))?;
        }
    }
    conn.execute_batch(SCHEMA_V7)
        .context("could not create the vault index's tables")?;
    // `PRAGMA` takes no bound parameters, and the value is this crate's own
    // constant rather than anything read from the file.
    conn.execute_batch(&format!("PRAGMA user_version = {SCHEMA_VERSION};"))
        .context("could not stamp the vault index's schema version")?;
    Ok(())
}
