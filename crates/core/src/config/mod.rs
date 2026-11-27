//! Shale's settings, and the file they live in.
//!
//! That file is `<vault>/.shale/config.toml`. Shale's own files belong under
//! `.shale` rather than in the vault's root, where they would sit among the
//! notes as things the user never wrote; the file tree already refuses to show or
//! touch anything under a dot directory (see [`crate::Vault`]), so the config is
//! out of the way of the vault by construction.
//!
//! Everything in it is optional. [`Config::starter`] writes the core settings out
//! once, each with the comment that explains it, and after that a change rewrites
//! only the single line it touches ([`edit`]), so the file can stay exactly as
//! short as the user wants: a list of what they disagree with the defaults about.

mod edit;
mod profile;

pub use edit::{Value, write_setting};
pub use profile::McpProfile;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use anyhow::Context as _;
use serde::{Deserialize, Serialize};

/// The directory Shale keeps its own files in, under the vault root: the config,
/// the vault's theme files, and the database and cache that will join them.
pub const DIR: &str = ".shale";

/// The config file's name inside [`DIR`].
pub const FILE: &str = "config.toml";

/// Top-level Shale configuration, loaded from `<vault>/.shale/config.toml`
/// (all fields optional; defaults apply when absent).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    #[serde(default)]
    pub editor: EditorConfig,
    #[serde(default)]
    pub appearance: AppearanceConfig,
    #[serde(default)]
    pub spellcheck: SpellcheckConfig,
    #[serde(default)]
    pub links: LinksConfig,
    #[serde(default)]
    pub index: IndexConfig,
    #[serde(default)]
    pub attachments: AttachmentsConfig,
    #[serde(default)]
    pub gm: GmConfig,
    #[serde(default)]
    pub mcp: McpConfig,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct EditorConfig {
    /// Vim-style normal/insert mode bindings.
    pub vim_mode: bool,
    /// Soft-wrap long lines.
    pub line_wrap: bool,
    /// Show the file tree on startup.
    pub show_file_tree: bool,
    /// Write the note to disk on its own: once [`Self::autosave_after_ms`] has
    /// passed with the typing stopped, when the window loses focus, and before a
    /// quit. On by default — a note editor that can lose work is worse than one
    /// that writes a file the user did not ask it to.
    pub autosave: bool,
    /// How long the note must sit untouched before an autosave writes it. Long
    /// enough that it never lands between two keystrokes.
    pub autosave_after_ms: u64,
}

impl Default for EditorConfig {
    fn default() -> Self {
        Self {
            vim_mode: true,
            line_wrap: true,
            show_file_tree: true,
            autosave: true,
            autosave_after_ms: 2000,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct AppearanceConfig {
    /// The palette the editor draws with: a built-in (`dark`, `light`, or one of
    /// the family palettes — Catppuccin, Tokyo Night, Gruvbox, Nord, Dracula,
    /// Solarized, One and Rosé Pine; see [`crate::theme::Palette::BUILT_INS`] for
    /// the names), or the name of a `<vault>/.shale/themes/<name>.toml` file (see
    /// [`crate::theme`]). **Empty is the default**, and empty is not a name: it asks
    /// the desktop which of dark or light to open in, falling back to
    /// [`Palette::DEFAULT_NAME`] when the desktop has no answer (`design-language.md`
    /// §15). Choosing a theme by hand stops the following.
    pub theme: String,
    /// UI font size in points.
    pub font_size: f32,
    /// Font family for the editor. Empty means "pick a monospace family that is
    /// actually installed" (see the app's `theme::pick_mono_family`): on Linux a
    /// family name is matched literally, so the generic name `monospace` matches
    /// no family and the platform falls back to a proportional UI font.
    pub font_family: String,
    /// Live preview (render markdown while editing).
    pub live_preview: bool,
}

impl Default for AppearanceConfig {
    fn default() -> Self {
        Self {
            // Empty means "ask the desktop" (§15), which is the default a new vault
            // gets: no palette is a preference nobody has expressed yet.
            theme: String::new(),
            font_size: 14.0,
            font_family: String::new(),
            live_preview: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SpellcheckConfig {
    /// Ask a language server for spelling and grammar notes. On by default; when
    /// the server is not installed Shale simply has nothing to show.
    pub enabled: bool,
    /// The command that starts the server, spoken to over standard input and
    /// output using the Language Server Protocol.
    pub command: String,
    /// Arguments for it. `--stdio` is what moves harper-ls off its default TCP
    /// port and onto the pipes.
    pub args: Vec<String>,
}

impl Default for SpellcheckConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            command: "harper-ls".to_string(),
            args: vec!["--stdio".to_string()],
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct LinksConfig {
    /// Show the hover card over a link whose **shown text is not the note's name**:
    /// `[[masked|anon]]`, or `[[anon]]` where some note declares `aliases: [anon]`.
    /// On by default — an aliased link is exactly where a reader wonders where it goes.
    ///
    /// Off leaves the card for plain `[[note]]` links, so a note full of aliases stays
    /// quiet under the pointer. Following an aliased link works either way; the setting
    /// is only about the card that appears without being asked.
    pub hover_aliased: bool,
}

impl Default for LinksConfig {
    fn default() -> Self {
        Self {
            hover_aliased: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct IndexConfig {
    /// Keep `.shale/shale.db` up to date: the index of notes, tags and links the
    /// word count and (later) the graph, search and agent read. On by default.
    ///
    /// Off means those features have nothing to read, exactly as if the DB file had
    /// been deleted — which is always a safe thing to do to it, because the notes
    /// are the source of truth and the index is a cache.
    pub enabled: bool,
}

impl Default for IndexConfig {
    fn default() -> Self {
        Self { enabled: true }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct AttachmentsConfig {
    /// The vault-relative folder a pasted or dropped picture is written into
    /// (roadmap P4.12). `attachments` by default: one predictable folder, which is
    /// what the graph's attachment nodes and a reader hunting for a file both expect.
    ///
    /// It is checked like any name the app is handed: it cannot be empty and cannot
    /// reach into a dot-folder, and a value that fails is said at the capture that
    /// tried to use it rather than at the door.
    pub folder: String,
}

impl Default for AttachmentsConfig {
    fn default() -> Self {
        Self {
            folder: crate::attachments::attachments_rel()
                .to_string_lossy()
                .into_owned(),
        }
    }
}

/// The GM toolkit's vocabulary knobs (roadmap P7.4). The screen itself is not
/// configured — it is the note that declares `type: gm-screen` — so this section
/// holds only the two answers the session spine needs that the vault cannot be
/// asked for on every command.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct GmConfig {
    /// The campaign name written into a new session note's `campaign:` prop
    /// (the session-spine ruling). Empty means no campaign named: the prop is
    /// left out rather than minted empty, because an empty prop is a field the
    /// author is always meant to fill in later.
    pub campaign: String,
    /// The vault-relative folder holding the session notes — the daily-notes
    /// pattern the spine ruling names, with `Session <n>.md` as the name.
    /// Checked like every name the app is handed: refused at the command that
    /// tried to use it, not repaired at the door.
    pub session_folder: String,
}

impl Default for GmConfig {
    fn default() -> Self {
        Self {
            campaign: String::new(),
            session_folder: "sessions".to_string(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct McpConfig {
    /// Answer an MCP client's questions about the **window** while it is open: the
    /// open note, the cursor and selection, the jump chain. A loopback-only HTTP
    /// server, whose port the app writes to `.shale/mcp.lock`. On by default.
    ///
    /// Off means there is no live surface at all: `shale-mcp` still serves the vault
    /// and the index, and says so in `shale://status`. Nothing about the vault
    /// changes either way — the server reads the window and never the notes.
    pub live: bool,
    /// The named agent scopes, spelled `[mcp.profile."writing-help"]` in the file.
    /// `shale-mcp --profile writing-help` picks one; a connection with no profile
    /// gets the whole vault, which is what it has always got. What a profile may and
    /// may not do is [`McpProfile`]'s business, and the server — never the client —
    /// is the one that enforces it.
    pub profile: BTreeMap<String, McpProfile>,
}

impl Default for McpConfig {
    fn default() -> Self {
        Self {
            live: true,
            profile: BTreeMap::new(),
        }
    }
}

impl Config {
    /// `<vault>/.shale`: where Shale keeps its own files inside a vault.
    pub fn shale_dir(vault_root: &Path) -> PathBuf {
        vault_root.join(DIR)
    }

    /// `<vault>/.shale/config.toml`.
    pub fn path(vault_root: &Path) -> PathBuf {
        Self::shale_dir(vault_root).join(FILE)
    }

    /// Read the vault's config, or defaults when there is none. Read-only: it
    /// creates nothing. An app opening a vault wants [`Config::load_or_create`].
    pub fn load(vault_root: &Path) -> anyhow::Result<(Config, Vec<String>)> {
        Config::load_file(&Self::path(vault_root))
    }

    /// Read one config file by path, defaults when that file does not exist.
    /// Parsing is lenient (see [`Config::from_toml_lenient`]): the warnings
    /// name whatever had to be ignored, so a config this Shale does not fully
    /// understand opens the vault instead of barring it.
    pub fn load_file(path: &Path) -> anyhow::Result<(Config, Vec<String>)> {
        if !path.is_file() {
            return Ok((Config::default(), Vec::new()));
        }
        let text = std::fs::read_to_string(path)
            .with_context(|| format!("reading config {}", path.display()))?;
        Ok(Config::from_toml_lenient(&text))
    }

    /// Read the vault's config, making sure the file exists first: a vault with
    /// no config at all gets [`Config::starter`] written into
    /// `.shale/config.toml`, and a vault whose config is still the root-level
    /// `shale.toml` Shale used to keep it in has that file **moved** into
    /// `.shale`.
    ///
    /// Moved rather than also read, because there is one config location now: a
    /// second place to read from is a second place to wonder about later.
    pub fn load_or_create(
        vault_root: &Path,
    ) -> anyhow::Result<(Config, ConfigSource, Vec<String>)> {
        let path = Self::path(vault_root);
        let shale_dir = Self::shale_dir(vault_root);
        let source = if path.is_file() {
            ConfigSource::File
        } else if let Some(legacy) = legacy_path(vault_root) {
            std::fs::create_dir_all(&shale_dir)
                .with_context(|| format!("creating {}", shale_dir.display()))?;
            std::fs::rename(&legacy, &path)
                .with_context(|| format!("moving {} to {}", legacy.display(), path.display()))?;
            ConfigSource::Moved
        } else {
            std::fs::create_dir_all(&shale_dir)
                .with_context(|| format!("creating {}", shale_dir.display()))?;
            std::fs::write(&path, Self::starter())
                .with_context(|| format!("writing config {}", path.display()))?;
            ConfigSource::Created
        };
        let (config, warnings) = Config::load_file(&path)?;
        Ok((config, source, warnings))
    }

    pub fn from_toml(text: &str) -> anyhow::Result<Config> {
        Ok(toml::from_str(text)?)
    }

    /// Parse for startup, leniently: a config this Shale does not fully
    /// understand must not bar the door, because a user who cannot open the
    /// app cannot fix the file that kept it shut. Unknown sections and unknown
    /// fields inside known sections are dropped and named in the warnings, and
    /// what the file *does* say still applies. A file that is not TOML at all,
    /// or whose known settings are malformed past repair, yields the defaults
    /// with a warning — the vault still opens, and the status line says so.
    ///
    /// The strict parser ([`Config::from_toml`]) stays strict, and stays what
    /// the settings path uses: a command that changes one setting must refuse
    /// a typo to the face that typed it. Only the way *in* is lenient.
    pub fn from_toml_lenient(text: &str) -> (Config, Vec<String>) {
        let mut warnings = Vec::new();
        let mut table = match text.parse::<toml::Table>() {
            Ok(table) => table,
            Err(err) => {
                warnings.push(format!(
                    "the config file is not valid TOML ({err}); starting with defaults"
                ));
                return (Config::default(), warnings);
            }
        };
        // The schema oracle: the default config serialized is exactly the
        // shape this Shale understands. Prune two levels deep only — unknown
        // sections, and unknown fields inside known sections. Deeper than
        // that, names belong to the user (`[mcp.profile.writing]`), and a
        // malformed value there is the repair-past-hope case below.
        let schema = toml::Value::try_from(Config::default())
            .expect("the default config is a config file this Shale can read");
        let schema = schema.as_table().expect("the config is a table");
        let unknown_sections: Vec<String> = table
            .keys()
            .filter(|key| !schema.contains_key(*key))
            .cloned()
            .collect();
        for section in unknown_sections {
            table.remove(&section);
            warnings.push(format!("ignored unknown section [{section}]"));
        }
        for (section, value) in table.iter_mut() {
            let (Some(toml::Value::Table(known)), Some(fields)) =
                (schema.get(section), value.as_table_mut())
            else {
                continue;
            };
            let unknown_fields: Vec<String> = fields
                .keys()
                .filter(|key| !known.contains_key(*key))
                .cloned()
                .collect();
            for field in unknown_fields {
                fields.remove(&field);
                warnings.push(format!("ignored unknown field {field} in [{section}]"));
            }
        }
        match Config::deserialize(toml::Value::Table(table)) {
            Ok(config) => (config, warnings),
            Err(err) => {
                warnings.push(format!(
                    "the config could not be understood ({err}); starting with defaults"
                ));
                (Config::default(), warnings)
            }
        }
    }

    /// The config file Shale writes for a vault that has none: the core settings,
    /// each at its default, each with the comment that explains it.
    ///
    /// It parses to exactly [`Config::default`], which is what lets it be a
    /// snippet rather than a dump: every line in it is a line the user may
    /// delete, and a setting added later need not appear until it changes.
    pub fn starter() -> &'static str {
        r#"# Shale reads this file when it opens the vault. Every key is optional, and
# every value here is already the default: delete any line you do not care about
# and Shale uses its default for it. Shale rewrites a line when it changes a
# setting of its own (a theme you pick, say), and leaves the rest of the file,
# comments included, exactly as it finds it.

[editor]
# Vim-style normal/insert bindings, soft wrap, and the file tree on startup.
vim_mode = true
line_wrap = true
show_file_tree = true
# The note is written on its own: once typing has stopped for this long, when
# the window loses focus, and before a quit. `:w` still works; it is just rarely
# the difference between keeping the note and losing it.
autosave = true
autosave_after_ms = 2000

[appearance]
# The palette: a built-in, or the name of a file in .shale/themes/<name>.toml.
# The built-ins are Shale's own "dark" and "light" plus the families it ships:
#   Catppuccin   "latte" "frappe" "macchiato" "mocha" (also "catppuccin-mocha")
#   Tokyo Night  "tokyo-night" "tokyo-night-storm" "tokyo-night-light"
#   Gruvbox      "gruvbox-dark" "gruvbox-light"
#   Nord, Dracula   "nord" "dracula"
#   Solarized    "solarized-dark" "solarized-light"
#   One          "one-dark" "one-light"
#   Rose Pine    "rose-pine" "rose-pine-moon" "rose-pine-dawn"
# Picking a theme in the app rewrites this line, so the choice survives a restart.
# An empty name names no palette at all, which is the default: the window opens in
# Shale's dark and follows the desktop's own dark-or-light setting instead --
# "dark" for a dark desktop, "light" for a light one. Choosing a theme by hand
# stops the following, and so does writing a name here.
theme = ""
# Body text size in points; headings and line heights are scaled from it.
font_size = 14.0
# Empty means "pick a monospace family that is actually installed".
font_family = ""
# Hide the markdown syntax of a row the cursor is not on.
live_preview = true

[spellcheck]
# The language server that finds spelling and grammar notes. A server that is not
# installed simply means nothing gets underlined.
enabled = true
command = "harper-ls"
args = ["--stdio"]

[links]
# The card that appears when the pointer rests on a [[wiki-link]]. On covers every link,
# including one whose shown text is not the note's name — `[[masked|anon]]`, or `[[anon]]`
# where a note declares `aliases: [anon]`. Off leaves the card to plain links, so a note
# written with aliases stays quiet under the pointer. Following a link is the same either
# way.
hover_aliased = true

[index]
# The vault index: .shale/shale.db, a cache of notes, tags, links and word counts.
# Deleting that file is always safe — the notes are the source of truth and Shale
# rebuilds the index from them. Off leaves it unwritten, and the features that read
# it say so rather than guessing.
enabled = true

[attachments]
# Where a pasted or dropped picture is written inside the vault. One folder,
# vault-relative; it cannot be empty and cannot start with a dot. A capture never
# overwrites a file that is already there — a name in use gets a `-2` on the end.
folder = "attachments"

[gm]
# The GM toolkit's vocabulary (roadmap P7.4). The GM screen is not named here: it
# is the note that declares `type: gm-screen` in its frontmatter, and `:gm-screen`
# finds it (or starts one). These two keys answer for the session spine:
# `campaign` is written into a new session note's `campaign:` prop (empty leaves
# the prop out), and `session_folder` is where `:session <n>` keeps its notes.
campaign = ""
session_folder = "sessions"

[mcp]
# The live channel an MCP client can ask about while the window is open: which note
# is open, where the cursor and selection are, the jump chain. It listens on
# loopback only and writes its port to .shale/mcp.lock; the separate `shale-mcp`
# process is what reaches the vault itself. Off leaves the live questions unanswered
# and the vault tools working.
live = true

# A profile is what an agent is allowed to touch, and `shale-mcp --profile <name>`
# chooses one. Without a profile an agent sees the whole vault, so a profile is how
# you narrow that: `read` and `write` are path patterns, `deny` beats both, `tools`
# is the list the agent may call (empty is all of them), and `review` would queue
# its edits for you instead of writing them straight through.
#
# A pattern with no wildcards is a folder or a note and everything under it; `*` is
# one folder, `**` is any depth. Uncomment and change to taste.
# [mcp.profile."writing-help"]
# read = ["**"]
# write = ["inbox/", "drafts/"]
# deny = ["journal/"]
# tools = ["list_notes", "read_note", "write_note", "search_notes", "backlinks",
#           "list_queries", "read_query", "run_query"]
"#
    }
}

/// Where the settings a running Shale opened with came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConfigSource {
    /// `<vault>/.shale/config.toml` was already there.
    File,
    /// Written from [`Config::starter`] because the vault had no config at all.
    Created,
    /// Moved out of the vault root, where Shale's config used to sit.
    Moved,
}

/// The root-level `shale.toml`, for a vault that still has one.
fn legacy_path(vault_root: &Path) -> Option<PathBuf> {
    let path = vault_root.join("shale.toml");
    path.is_file().then_some(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::Palette;

    #[test]
    fn defaults_when_missing_fields() {
        let cfg = Config::from_toml("[editor]\nvim_mode = false").unwrap();
        assert!(!cfg.editor.vim_mode);
        assert!(cfg.editor.line_wrap);
        assert!(cfg.appearance.live_preview);
        assert_eq!(cfg.appearance.font_size, 14.0);
        assert_eq!(cfg.appearance.font_family, "");
        // A config that says nothing about the theme names no palette, which is not
        // the same as naming the fallback: it is the request to ask the desktop
        // (§15). The fallback is what shows while that question is in the air, and
        // what shows when the desktop has no answer.
        assert_eq!(cfg.appearance.theme, "");
        assert!(
            Palette::built_in(Palette::DEFAULT_NAME).is_some(),
            "the palette a desktop-less vault lands on has to be a built-in"
        );
    }

    /// Autosave is on, and its pause is long enough to never land between two
    /// keystrokes.
    #[test]
    fn autosave_is_on_and_waits_for_a_pause() {
        let cfg = Config::from_toml("").unwrap();
        assert!(cfg.editor.autosave);
        assert_eq!(cfg.editor.autosave_after_ms, 2000);

        let cfg = Config::from_toml("[editor]\nautosave = false\n").unwrap();
        assert!(!cfg.editor.autosave);
        // Turning it off does not invent a delay, and a delay without a number
        // stays the default.
        assert_eq!(cfg.editor.autosave_after_ms, 2000);

        let cfg = Config::from_toml("[editor]\nautosave_after_ms = 500\n").unwrap();
        assert_eq!(cfg.editor.autosave_after_ms, 500);
        assert!(cfg.editor.autosave);
    }

    /// Focus mode and typewriter scroll are **not** config keys: they are state
    /// the user chose in a running window, which belongs with the session file
    /// (roadmap P1.8), not with the settings they edit by hand. A config that
    /// still names them is refused rather than quietly ignored, because a typo in
    /// a config is the same shape as a removed key and deserves the same message.
    #[test]
    fn focus_and_typewriter_are_not_config_keys() {
        for key in ["focus = ", "focus_scope = ", "typewriter = "] {
            assert!(
                !Config::starter().contains(key),
                "the starter does not offer {key}"
            );
        }
        for key in [
            "focus = true",
            "focus_scope = \"section\"",
            "typewriter = true",
        ] {
            let err = Config::from_toml(&format!("[editor]\n{key}\n")).unwrap_err();
            assert!(
                err.to_string().contains("unknown field"),
                "{key} is refused, not ignored: {err}"
            );
        }
    }

    /// The way *in* is lenient even though the settings path is strict: a
    /// config written by a newer Shale (or carrying a stray section) must not
    /// bar the vault, because a user who cannot open the app cannot fix the
    /// file that kept it shut.
    #[test]
    fn a_config_from_a_newer_shale_still_opens_the_vault() {
        let (cfg, warnings) = Config::from_toml_lenient(
            "[frobnicate]\ncadence = 3\n[editor]\nvim_mode = true\nbogus = 1\n",
        );
        assert!(cfg.editor.vim_mode, "what this Shale knows still applies");
        assert_eq!(warnings.len(), 2, "both drops are named: {warnings:?}");
        assert!(warnings.iter().any(|w| w.contains("[frobnicate]")));
        assert!(warnings.iter().any(|w| w.contains("bogus")));
    }

    /// The pruning stops at the section's own fields: profile names belong to
    /// the user, and an empty default schema must not eat them.
    #[test]
    fn user_profiles_survive_the_lenient_parse() {
        let (cfg, warnings) =
            Config::from_toml_lenient("[mcp.profile.writing]\nread = [\"inbox/\"]\n");
        assert!(cfg.mcp.profile.contains_key("writing"));
        assert!(warnings.is_empty(), "nothing was dropped: {warnings:?}");
    }

    /// Past repair — a *known* setting whose value no pruning can save — the
    /// vault still opens on defaults, with the failure named.
    #[test]
    fn a_malformed_known_setting_falls_back_with_a_warning() {
        let (cfg, warnings) = Config::from_toml_lenient("[editor]\nvim_mode = \"yes\"\n");
        assert_eq!(cfg, Config::default());
        assert_eq!(warnings.len(), 1, "the fallback is announced: {warnings:?}");
        assert!(warnings[0].contains("defaults"));
    }

    #[test]
    fn a_theme_can_be_named() {
        let cfg = Config::from_toml("[appearance]\ntheme = \"gruvbox\"\nfont_size = 12.0").unwrap();
        assert_eq!(cfg.appearance.theme, "gruvbox");
        assert_eq!(cfg.appearance.font_size, 12.0);
    }

    /// Spellcheck is on by default and names the server it expects to find.
    #[test]
    fn spellcheck_defaults_to_harper_over_stdio() {
        let cfg = Config::from_toml("").unwrap();
        assert!(cfg.spellcheck.enabled);
        assert_eq!(cfg.spellcheck.command, "harper-ls");
        assert_eq!(cfg.spellcheck.args, vec!["--stdio"]);

        let cfg = Config::from_toml("[spellcheck]\nenabled = false\n").unwrap();
        assert!(!cfg.spellcheck.enabled);
        assert_eq!(cfg.spellcheck.command, "harper-ls");
    }

    /// The live channel is on unless the vault says otherwise. Off is not "answers
    /// nothing" but "binds nothing": the window has no port at all, and `shale-mcp`
    /// reports the vault half alone (roadmap P2.3).
    #[test]
    fn the_live_channel_is_on_by_default() {
        let cfg = Config::from_toml("").unwrap();
        assert!(cfg.mcp.live);

        let cfg = Config::from_toml("[mcp]\nlive = false\n").unwrap();
        assert!(!cfg.mcp.live);
    }

    /// Captured attachments go to `attachments/` unless the vault names another
    /// folder (roadmap P4.12 M5). The value is a plain string here — the folder
    /// rules (not empty, no dot-folder) belong to the capture that writes with it,
    /// so a bad value is said at the paste that tried to use it rather than being
    /// silently replaced at the door.
    #[test]
    fn the_attachment_folder_is_configurable() {
        let cfg = Config::from_toml("").unwrap();
        assert_eq!(cfg.attachments.folder, "attachments");

        let cfg = Config::from_toml("[attachments]\nfolder = \"assets/pics\"\n").unwrap();
        assert_eq!(cfg.attachments.folder, "assets/pics");

        // The starter names the key, so a fresh vault shows the reader it exists.
        assert!(Config::starter().contains("folder = \"attachments\""));
    }

    /// The GM toolkit's two spine keys (roadmap P7.4). The screen is not a key —
    /// it is the note that declares `type: gm-screen` — so the only answers here
    /// are the campaign name (empty leaves the prop out of a new session note)
    /// and the session folder. The starter names both.
    #[test]
    fn the_gm_spine_keys_are_configurable() {
        let cfg = Config::from_toml("").unwrap();
        assert_eq!(cfg.gm.campaign, "");
        assert_eq!(cfg.gm.session_folder, "sessions");

        let cfg = Config::from_toml(
            "[gm]\ncampaign = \"Curse of Strahd\"\nsession_folder = \"games/curse\"\n",
        )
        .unwrap();
        assert_eq!(cfg.gm.campaign, "Curse of Strahd");
        assert_eq!(cfg.gm.session_folder, "games/curse");

        assert!(Config::starter().contains("session_folder = \"sessions\""));
    }

    /// A profile is a named table under `[mcp.profile]`, and the keys it does not
    /// write keep their defaults — so narrowing an agent means naming only what is
    /// narrower.
    #[test]
    fn a_profile_is_a_named_table() {
        let cfg = Config::from_toml(
            r#"
[mcp.profile."writing-help"]
write = ["inbox/", "drafts/"]
deny = ["journal/"]
tools = ["read_note", "write_note"]
"#,
        )
        .unwrap();
        let profile = &cfg.mcp.profile["writing-help"];
        assert_eq!(profile.write, vec!["inbox/", "drafts/"]);
        assert_eq!(profile.deny, vec!["journal/"]);
        assert_eq!(profile.read, vec!["**"], "unwritten keys keep the default");
        assert!(!profile.review);

        assert!(profile.can_write(Path::new("inbox/idea.md")));
        assert!(!profile.can_write(Path::new("journal/february.md")));
        assert!(!profile.allows_tool("backlinks"));

        // A typo inside a profile is a typo, not a setting nobody looked at.
        assert!(Config::from_toml("[mcp.profile.x]\nnope = true").is_err());
    }

    #[test]
    fn full_config_roundtrips() {
        let toml = r#"
[editor]
vim_mode = false
line_wrap = false
show_file_tree = false

[appearance]
font_size = 16.5
font_family = "Iosevka"
live_preview = false
theme = "light"

[spellcheck]
command = "my-ls"
args = ["--stdio", "--quiet"]

[mcp]
live = false
"#;
        let cfg = Config::from_toml(toml).unwrap();
        assert!(!cfg.editor.vim_mode);
        assert_eq!(cfg.appearance.font_size, 16.5);
        assert_eq!(cfg.appearance.font_family, "Iosevka");
        assert_eq!(cfg.appearance.theme, "light");
        assert_eq!(cfg.spellcheck.command, "my-ls");
        assert_eq!(cfg.spellcheck.args, vec!["--stdio", "--quiet"]);
        assert!(!cfg.mcp.live);
    }

    #[test]
    fn unknown_keys_rejected() {
        assert!(Config::from_toml("[editor]\nnope = true").is_err());
    }

    #[test]
    fn load_missing_file_gives_defaults() {
        let dir = tempfile::tempdir().unwrap();
        let cfg = Config::load(dir.path()).unwrap().0;
        assert_eq!(cfg, Config::default());
    }

    /// Shale's own files live under `.shale`, not in the vault's root among the
    /// notes.
    #[test]
    fn the_config_is_under_the_shale_dir() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(
            Config::path(dir.path()),
            dir.path().join(".shale").join("config.toml")
        );
        assert!(
            Config::load(dir.path()).is_ok_and(|(c, _)| c == Config::default()),
            "and reading a vault with no config is not an error"
        );
    }

    #[test]
    fn opening_a_fresh_vault_writes_the_starter() {
        let dir = tempfile::tempdir().unwrap();
        let (cfg, source, _) = Config::load_or_create(dir.path()).unwrap();
        assert_eq!(source, ConfigSource::Created);
        assert_eq!(cfg, Config::default());
        assert!(Config::path(dir.path()).is_file());

        // A second opening reads the file rather than writing over it, which is
        // what lets a hand-edit (or a saved theme) survive a restart.
        std::fs::write(Config::path(dir.path()), "[appearance]\ntheme = \"nord\"\n").unwrap();
        let (cfg, source, _) = Config::load_or_create(dir.path()).unwrap();
        assert_eq!(source, ConfigSource::File);
        assert_eq!(cfg.appearance.theme, "nord");
    }

    /// A vault whose config is still the root-level `shale.toml` has that file
    /// **moved**, not copied and not quietly ignored: the settings follow the
    /// vault, and there is still exactly one place config can come from.
    #[test]
    fn an_old_root_config_is_moved_into_the_shale_dir() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("shale.toml"),
            "[appearance]\ntheme = \"nord\"\n",
        )
        .unwrap();
        let (cfg, source, _) = Config::load_or_create(dir.path()).unwrap();
        assert_eq!(source, ConfigSource::Moved);
        assert_eq!(cfg.appearance.theme, "nord");
        assert!(
            !dir.path().join("shale.toml").exists(),
            "moved, not copied: nothing is left in the vault root"
        );
        assert!(Config::path(dir.path()).is_file());
    }
}
