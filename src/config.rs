//! TOML configuration with layered precedence.
//!
//! Load order (first found wins, no merging — keep it predictable):
//!   1. `./.statusline.toml`                (project)
//!   2. `$CLAUDE_CONFIG_DIR/statusline.toml` or `~/.claude/statusline.toml`
//!   3. `$XDG_CONFIG_HOME/statusline/config.toml` or `~/.config/statusline/config.toml`
//!
//! Missing/invalid file → built-in defaults (the tool must always render).
//!
//! Every option is a typed enum rather than a free string, so a typo
//! (`color = "trucolor"`) is reported on stderr instead of silently degrading
//! to whatever the fallback arm happened to be.
//!
//! Env vars (`STATUSLINE_LAYOUT`, `NO_COLOR`, …) still apply and take
//! precedence over the file for the values they cover.

use crate::git::{GitOptions, UntrackedMode};
use crate::model::BurnMode;
use crate::render::Layout;
use crate::theme::{ColorMode, GlyphMode};
use serde::Deserialize;
use std::env;
use std::path::PathBuf;

/// Row layout. `multi` is the default aligned block.
#[derive(Debug, Deserialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum LayoutOpt {
    Multi,
    Single,
}

/// Icon vocabulary. `auto` defers to locale/terminal detection.
#[derive(Debug, Deserialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum GlyphOpt {
    Auto,
    Ascii,
    Unicode,
    Nerd,
}

/// Color depth. `auto` defers to `NO_COLOR`/`COLORTERM`/`TERM` detection.
#[derive(Debug, Deserialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ColorOpt {
    Auto,
    Off,
    #[serde(rename = "16")]
    Ansi16,
    #[serde(rename = "256")]
    Ansi256,
    Truecolor,
}

/// Burn-rate denominator.
#[derive(Debug, Deserialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum BurnOpt {
    Api,
    Wall,
    Off,
}

/// How much of the untracked set `git status` should scan.
#[derive(Debug, Deserialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum UntrackedOpt {
    No,
    Normal,
    All,
}

#[derive(Debug, Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub layout: Option<LayoutOpt>,
    pub glyphs: Option<GlyphOpt>,
    pub color: Option<ColorOpt>,
    pub burn: Option<BurnOpt>,
    pub git: GitConfig,
    pub segments: Segments,
}

#[derive(Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct GitConfig {
    pub untracked: UntrackedOpt,
    pub tags: bool,
}

impl Default for GitConfig {
    fn default() -> Self {
        Self {
            untracked: UntrackedOpt::Normal,
            tags: false,
        }
    }
}

/// Per-segment on/off. All default to on.
#[derive(Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Segments {
    pub git: bool,
    pub model: bool,
    pub context: bool,
    pub lines: bool,
    pub changes: bool,
    pub cost: bool,
    pub block: bool,
    pub week: bool,
}

impl Default for Segments {
    fn default() -> Self {
        Self {
            git: true,
            model: true,
            context: true,
            lines: true,
            changes: true,
            cost: true,
            block: true,
            week: true,
        }
    }
}

impl Config {
    /// Load from the first existing config path, or defaults.
    pub fn load() -> Self {
        for path in candidate_paths() {
            if let Ok(text) = std::fs::read_to_string(&path) {
                // A malformed config should not break the statusline: warn to
                // stderr (harmless — statusline reads stdout) and use defaults.
                match toml::from_str::<Config>(&text) {
                    Ok(cfg) => return cfg,
                    Err(e) => {
                        eprintln!("statusline: ignoring invalid config {path:?}: {e}");
                        return Config::default();
                    }
                }
            }
        }
        Config::default()
    }

    pub fn git_options(&self) -> GitOptions {
        let untracked = match self.git.untracked {
            UntrackedOpt::No => UntrackedMode::No,
            UntrackedOpt::All => UntrackedMode::All,
            UntrackedOpt::Normal => UntrackedMode::Normal,
        };
        GitOptions {
            untracked,
            tags: self.git.tags,
            lines: self.segments.lines,
        }
    }

    /// Resolve layout: env `STATUSLINE_LAYOUT` overrides file overrides default.
    pub fn layout(&self) -> Layout {
        self.layout_with(env_value("STATUSLINE_LAYOUT").as_deref())
    }

    fn layout_with(&self, env: Option<&str>) -> Layout {
        let from_env = env.and_then(|v| {
            choice(
                v,
                &[("multi", LayoutOpt::Multi), ("single", LayoutOpt::Single)],
            )
            .or_else(|| warn_ignored("STATUSLINE_LAYOUT", v, "multi, single"))
        });
        match from_env.or(self.layout) {
            Some(LayoutOpt::Single) => Layout::Single,
            Some(LayoutOpt::Multi) | None => Layout::Multi,
        }
    }

    /// Widest row the bar may print, from `COLUMNS` (Claude Code sets it to
    /// the terminal width on every run). Unset or not a positive number →
    /// unbounded, the behaviour of a plain shell.
    pub fn max_width(&self) -> Option<usize> {
        width_from(env::var("COLUMNS").ok().as_deref())
    }

    /// Resolve glyph mode: env `STATUSLINE_GLYPHS` overrides file overrides
    /// locale/terminal detection — the same order as the layout.
    pub fn glyph_mode(&self) -> GlyphMode {
        self.glyph_mode_with(env_value("STATUSLINE_GLYPHS").as_deref())
    }

    fn glyph_mode_with(&self, env: Option<&str>) -> GlyphMode {
        let from_env = env.and_then(|v| {
            choice(
                v,
                &[
                    ("auto", GlyphOpt::Auto),
                    ("ascii", GlyphOpt::Ascii),
                    ("unicode", GlyphOpt::Unicode),
                    ("nerd", GlyphOpt::Nerd),
                ],
            )
            .or_else(|| warn_ignored("STATUSLINE_GLYPHS", v, "auto, ascii, unicode, nerd"))
        });
        match from_env.or(self.glyphs) {
            Some(GlyphOpt::Ascii) => GlyphMode::Ascii,
            Some(GlyphOpt::Unicode) => GlyphMode::Unicode,
            Some(GlyphOpt::Nerd) => GlyphMode::Nerd,
            Some(GlyphOpt::Auto) | None => crate::theme::detect_glyph_mode(),
        }
    }

    /// Resolve burn-rate basis (default: API/active time).
    pub fn burn_mode(&self) -> BurnMode {
        match self.burn {
            Some(BurnOpt::Wall) => BurnMode::Wall,
            Some(BurnOpt::Off) => BurnMode::Off,
            Some(BurnOpt::Api) | None => BurnMode::Api,
        }
    }

    /// Resolve color mode: an explicit file value wins, else env detection
    /// (`NO_COLOR`, `FORCE_COLOR`, `COLORTERM`, `TERM`). This order is the
    /// no-color.org rule: a user's own config file overrides `NO_COLOR`.
    pub fn color_mode(&self) -> ColorMode {
        match self.color {
            Some(ColorOpt::Off) => ColorMode::None,
            Some(ColorOpt::Ansi16) => ColorMode::Ansi16,
            Some(ColorOpt::Ansi256) => ColorMode::Ansi256,
            Some(ColorOpt::Truecolor) => ColorMode::Truecolor,
            Some(ColorOpt::Auto) | None => crate::theme::detect_color_mode(),
        }
    }
}

fn candidate_paths() -> Vec<PathBuf> {
    let mut paths = Vec::new();
    paths.push(PathBuf::from("./.statusline.toml"));

    if let Ok(dir) = env::var("CLAUDE_CONFIG_DIR") {
        paths.push(PathBuf::from(dir).join("statusline.toml"));
    } else if let Some(home) = home_dir() {
        paths.push(home.join(".claude").join("statusline.toml"));
    }

    if let Ok(xdg) = env::var("XDG_CONFIG_HOME") {
        paths.push(PathBuf::from(xdg).join("statusline").join("config.toml"));
    } else if let Some(home) = home_dir() {
        paths.push(home.join(".config").join("statusline").join("config.toml"));
    }
    paths
}

/// A set, non-empty environment variable.
fn env_value(key: &str) -> Option<String> {
    env::var(key).ok().filter(|v| !v.trim().is_empty())
}

/// Case-insensitive match of an env value against its allowed words.
fn choice<T: Copy>(value: &str, options: &[(&str, T)]) -> Option<T> {
    let value = value.trim();
    options
        .iter()
        .find(|(word, _)| word.eq_ignore_ascii_case(value))
        .map(|&(_, opt)| opt)
}

/// A misspelled env value is reported like a misspelled config value (on
/// stderr, which the harness does not display) and then ignored, so the file
/// or the default still applies.
fn warn_ignored<T>(key: &str, value: &str, expected: &str) -> Option<T> {
    eprintln!("statusline: ignoring {key}={value:?} (expected one of: {expected})");
    None
}

/// Claude Code's documentation asks for a bar at least four columns narrower
/// than the terminal: the room it keeps for spacing on each side.
const HARNESS_MARGIN: usize = 4;

fn width_from(columns: Option<&str>) -> Option<usize> {
    let cols: usize = columns?.trim().parse().ok().filter(|&c| c > 0)?;
    Some(cols.saturating_sub(HARNESS_MARGIN).max(1))
}

fn home_dir() -> Option<PathBuf> {
    home_from(env::var("HOME").ok(), env::var("USERPROFILE").ok())
}

/// `HOME`, else `USERPROFILE`. Claude Code on Windows runs the status line
/// through PowerShell when Git Bash is absent, and there only `USERPROFILE`
/// is set; without the fallback no home-based config file is ever found.
fn home_from(home: Option<String>, profile: Option<String>) -> Option<PathBuf> {
    [home, profile]
        .into_iter()
        .flatten()
        .find(|v| !v.is_empty())
        .map(PathBuf::from)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_all_on() {
        let c = Config::default();
        assert!(c.segments.git && c.segments.cost && c.segments.block);
        assert_eq!(c.git.untracked, UntrackedOpt::Normal);
        assert!(!c.git.tags);
    }

    #[test]
    fn parses_partial_toml() {
        let c: Config = toml::from_str(
            r#"
            layout = "single"
            glyphs = "nerd"
            [git]
            untracked = "no"
            tags = true
            [segments]
            block = false
        "#,
        )
        .unwrap();
        assert_eq!(c.layout, Some(LayoutOpt::Single));
        assert_eq!(c.glyph_mode(), GlyphMode::Nerd);
        assert_eq!(c.git_options().untracked, UntrackedMode::No);
        assert!(c.git.tags);
        assert!(!c.segments.block);
        assert!(c.segments.git); // untouched → default on
    }

    #[test]
    fn unknown_key_is_rejected() {
        let r: Result<Config, _> = toml::from_str("bogus_key = 1");
        assert!(r.is_err());
    }

    /// BP-004 regression: before typed options, a misspelled *value* fell
    /// through the catch-all arm and silently produced the default. A typo in
    /// a config must surface, not quietly change behaviour.
    #[test]
    fn invalid_value_is_rejected() {
        for bad in [
            r#"color = "trucolor""#,
            r#"layout = "sngle""#,
            r#"glyphs = "nerdfont""#,
            r#"burn = "wallclock""#,
            "[git]\nuntracked = \"banana\"",
        ] {
            let r: Result<Config, _> = toml::from_str(bad);
            assert!(r.is_err(), "expected {bad:?} to be rejected");
        }
    }

    /// STATUSLINE_GLYPHS lost to any explicit `glyphs` in the file, although
    /// the README says the env var overrides it (as STATUSLINE_LAYOUT did).
    #[test]
    fn env_overrides_the_file_for_glyphs_and_layout() {
        let c: Config = toml::from_str("glyphs = \"nerd\"\nlayout = \"single\"").unwrap();
        assert_eq!(c.glyph_mode_with(Some("ascii")), GlyphMode::Ascii);
        assert_eq!(c.glyph_mode_with(None), GlyphMode::Nerd);
        // Without a file value the env var still beats detection.
        let d = Config::default();
        assert_eq!(d.glyph_mode_with(Some("NERD")), GlyphMode::Nerd);
        assert_eq!(d.glyph_mode_with(Some("ascii")), GlyphMode::Ascii);
        assert_eq!(c.layout_with(Some("Multi")), Layout::Multi);
        assert_eq!(c.layout_with(None), Layout::Single);
    }

    /// A typo in an env value used to force the default (`STATUSLINE_LAYOUT=
    /// singel` meant multi, overriding the file); now it is reported and
    /// ignored, so the file's value stands.
    #[test]
    fn an_invalid_env_value_falls_back_to_the_file() {
        let c: Config = toml::from_str("glyphs = \"nerd\"\nlayout = \"single\"").unwrap();
        assert_eq!(c.layout_with(Some("singel")), Layout::Single);
        assert_eq!(c.glyph_mode_with(Some("nerdfont")), GlyphMode::Nerd);
    }

    #[test]
    fn width_comes_from_columns_minus_the_harness_margin() {
        assert_eq!(width_from(Some("120")), Some(116));
        assert_eq!(width_from(Some(" 80 ")), Some(76));
        assert_eq!(width_from(Some("3")), Some(1));
        for bad in [None, Some(""), Some("0"), Some("-5"), Some("wide")] {
            assert_eq!(width_from(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn home_falls_back_to_userprofile() {
        let p = |s: &str| Some(PathBuf::from(s));
        assert_eq!(home_from(Some("/h".into()), Some("C:/u".into())), p("/h"));
        assert_eq!(home_from(None, Some("C:/u".into())), p("C:/u"));
        assert_eq!(
            home_from(Some(String::new()), Some("C:/u".into())),
            p("C:/u")
        );
        assert_eq!(home_from(None, None), None);
    }

    #[test]
    fn color_override_wins() {
        let c: Config = toml::from_str(r#"color = "off""#).unwrap();
        assert_eq!(c.color_mode(), ColorMode::None);
    }

    #[test]
    fn numeric_color_levels_parse() {
        let c: Config = toml::from_str(r#"color = "256""#).unwrap();
        assert_eq!(c.color_mode(), ColorMode::Ansi256);
        let c: Config = toml::from_str(r#"color = "16""#).unwrap();
        assert_eq!(c.color_mode(), ColorMode::Ansi16);
    }

    #[test]
    fn burn_mode_resolves() {
        assert_eq!(Config::default().burn_mode(), BurnMode::Api);
        let w: Config = toml::from_str(r#"burn = "wall""#).unwrap();
        assert_eq!(w.burn_mode(), BurnMode::Wall);
        let o: Config = toml::from_str(r#"burn = "off""#).unwrap();
        assert_eq!(o.burn_mode(), BurnMode::Off);
    }

    /// `lines = false` must reach the git layer so the diff spawn is skipped.
    #[test]
    fn lines_segment_flows_into_git_options() {
        let c: Config = toml::from_str("[segments]\nlines = false").unwrap();
        assert!(!c.git_options().lines);
        assert!(Config::default().git_options().lines);
    }
}
