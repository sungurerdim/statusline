//! Theme: semantic color palette + glyph set, with automatic capability
//! detection and config override.
//!
//! Color palette is a Catppuccin-Mocha-inspired set — a popular, high-contrast,
//! accessible dark palette — mapped to semantic roles (branch, model, cost, …).
//! Colors degrade truecolor → 256 → 16 → none based on the terminal.
//!
//! Glyphs are auto-managed: universal Unicode by default (renders in almost any
//! modern font), upgraded to Nerd-Font icons only when opted in, downgraded to
//! pure ASCII on non-UTF-8 / dumb terminals. All overridable via config/env.

use std::env;

// ============================================================================
// Color
// ============================================================================

/// A semantic color: truecolor RGB plus a 16-color ANSI fallback code (30-37 /
/// 90-97) used when the terminal can't do 256/truecolor.
#[derive(Debug, Clone, Copy)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    /// SGR code for the 16-color fallback (e.g. 92 = bright green).
    pub ansi16: u8,
}

impl Color {
    const fn new(r: u8, g: u8, b: u8, ansi16: u8) -> Self {
        Self { r, g, b, ansi16 }
    }
}

/// How much color the terminal supports.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColorMode {
    None,
    Ansi16,
    Ansi256,
    Truecolor,
}

/// Semantic palette. One entry per meaning, not per literal color, so the whole
/// look can be retuned in one place.
pub struct Palette;

// One entry per role that a segment actually paints. Tones with no reader were
// removed rather than parked behind `#[allow(dead_code)]` — the compiler's own
// dead-code signal is worth more than a reserved palette slot.
impl Palette {
    // Catppuccin Mocha hexes with sensible bright-ANSI fallbacks.
    pub const GREEN: Color = Color::new(0xa6, 0xe3, 0xa1, 92); // branch, additions
    pub const MAUVE: Color = Color::new(0xcb, 0xa6, 0xf7, 95); // model
    pub const SKY: Color = Color::new(0x89, 0xdc, 0xeb, 96); // context, accent
    pub const YELLOW: Color = Color::new(0xf9, 0xe2, 0xaf, 93); // modified, cost
    pub const PEACH: Color = Color::new(0xfa, 0xb3, 0x87, 91); // burn, warning
    pub const RED: Color = Color::new(0xf3, 0x8b, 0xa8, 91); // danger, deletions
    pub const GRAY: Color = Color::new(0x6c, 0x70, 0x86, 90); // dim, separators
}

/// Wrap `text` in SGR codes for `color`, honoring the color mode. Bold optional.
pub fn paint(text: &str, color: Color, mode: ColorMode, bold: bool) -> String {
    if mode == ColorMode::None {
        return text.to_string();
    }
    let b = if bold { "1;" } else { "" };
    let fg = match mode {
        ColorMode::Truecolor => format!("38;2;{};{};{}", color.r, color.g, color.b),
        ColorMode::Ansi256 => format!("38;5;{}", rgb_to_256(color.r, color.g, color.b)),
        ColorMode::Ansi16 => color.ansi16.to_string(),
        ColorMode::None => unreachable!(),
    };
    format!("\x1b[{b}{fg}m{text}\x1b[0m")
}

/// Convert 24-bit RGB to the nearest xterm-256 index (6×6×6 cube + grayscale).
fn rgb_to_256(r: u8, g: u8, b: u8) -> u8 {
    // Grayscale ramp if the channel spread is tight.
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    if max - min < 10 {
        // 24-step gray ramp lives at 232..=255
        if max < 8 {
            return 16;
        }
        if max > 248 {
            return 231;
        }
        return 232 + ((max as u16 - 8) * 24 / 247) as u8;
    }
    let c = |v: u8| -> u16 {
        if v < 48 {
            0
        } else if v < 115 {
            1
        } else {
            ((v as u16 - 35) / 40).min(5)
        }
    };
    (16 + 36 * c(r) + 6 * c(g) + c(b)) as u8
}

/// Detect terminal color support from env (`NO_COLOR`, `FORCE_COLOR`,
/// `COLORTERM`, `TERM`). Config can override this at a higher layer.
pub fn detect_color_mode() -> ColorMode {
    // FORCE_COLOR wins both ways (0 = off, else on).
    if let Ok(fc) = env::var("FORCE_COLOR") {
        if fc == "0" || fc.eq_ignore_ascii_case("false") {
            return ColorMode::None;
        }
        return best_color_level();
    }
    // NO_COLOR: any non-empty value disables color (per no-color.org).
    if env::var("NO_COLOR").map(|v| !v.is_empty()).unwrap_or(false) {
        return ColorMode::None;
    }
    if env::var("TERM").map(|t| t == "dumb").unwrap_or(false) {
        return ColorMode::None;
    }
    best_color_level()
}

fn best_color_level() -> ColorMode {
    if let Ok(ct) = env::var("COLORTERM")
        && (ct.contains("truecolor") || ct.contains("24bit"))
    {
        return ColorMode::Truecolor;
    }
    match env::var("TERM") {
        Ok(t) if t.contains("256") => ColorMode::Ansi256,
        Ok(t) if t.is_empty() => ColorMode::Ansi16,
        Ok(_) => ColorMode::Ansi16,
        Err(_) => ColorMode::Ansi256, // no TERM (e.g. piped by a harness): assume modern
    }
}

// ============================================================================
// Glyphs
// ============================================================================

/// Which icon vocabulary to render with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GlyphMode {
    /// Pure ASCII — safe on any terminal/font.
    Ascii,
    /// Universal Unicode symbols present in almost all modern fonts.
    Unicode,
    /// Nerd-Font Private-Use-Area icons (opt-in; needs a patched font).
    Nerd,
}

/// The concrete glyphs a segment may use, resolved for the active mode.
pub struct Glyphs {
    pub branch: &'static str,
    pub ahead: &'static str,
    pub behind: &'static str,
    pub synced: &'static str,
    pub gone: &'static str,
    pub model: &'static str,
    pub context: &'static str,
    pub cost: &'static str,
    pub burn: &'static str,
    pub block: &'static str,
    pub week: &'static str,
    pub reset: &'static str,
    pub added: &'static str,
    pub removed: &'static str,
    pub modified: &'static str,
    pub conflict: &'static str,
    pub stash: &'static str,
    pub tag: &'static str,
    pub sep: &'static str,
}

impl Glyphs {
    pub fn for_mode(mode: GlyphMode) -> Self {
        match mode {
            GlyphMode::Ascii => Glyphs {
                branch: "",
                ahead: "^",
                behind: "v",
                synced: "ok",
                gone: "gone",
                model: "",
                context: "ctx",
                cost: "$",
                burn: "~",
                block: "5h",
                week: "7d",
                reset: "~",
                added: "+",
                removed: "-",
                modified: "~",
                conflict: "!",
                stash: "*",
                tag: "@",
                sep: "|",
            },
            GlyphMode::Unicode => Glyphs {
                branch: "\u{2325}",  // ⌥ (option) as a light branch mark
                ahead: "\u{25b3}",   // △
                behind: "\u{25bd}",  // ▽
                synced: "\u{2713}",  // ✓
                gone: "\u{2717}",    // ✗ upstream deleted
                model: "\u{25c9}",   // ◉
                context: "\u{25d4}", // ◔
                cost: "$",
                burn: "\u{1f525}", // 🔥 (widely supported emoji)
                block: "5h",
                week: "7d",
                reset: "\u{21bb}", // ↻
                added: "+",
                removed: "\u{2212}", // −
                modified: "~",
                conflict: "\u{26a0}", // ⚠
                stash: "\u{2691}",    // ⚑
                // Not 🏷: U+1F3F7 is text-presentation (narrow) by Unicode
                // but drawn as a two-cell emoji by many terminals, so no
                // width count can be right everywhere.
                tag: "@",
                sep: "\u{00b7}", // ·
            },
            GlyphMode::Nerd => Glyphs {
                branch: "\u{e0a0}",   // powerline branch
                ahead: "\u{f062}",    // arrow up
                behind: "\u{f063}",   // arrow down
                synced: "\u{f00c}",   // check
                gone: "\u{f05e}",     // ban
                model: "\u{f2db}",    // chip
                context: "\u{f1fe}",  // gauge
                cost: "\u{f155}",     // dollar
                burn: "\u{f490}",     // flame-ish
                block: "\u{f017}",    // clock
                week: "\u{f073}",     // calendar
                reset: "\u{f021}",    // refresh
                added: "\u{f067}",    // plus
                removed: "\u{f068}",  // minus
                modified: "\u{f040}", // pencil
                conflict: "\u{f421}", // git-merge conflict
                stash: "\u{f01c}",    // inbox
                tag: "\u{f02b}",      // tag
                sep: "\u{00b7}",      // ·
            },
        }
    }
}

impl Glyphs {
    /// Every glyph this set can emit, for the width invariant below.
    ///
    /// The destructuring pattern is the point: it is exhaustive, so adding a
    /// field to `Glyphs` fails to compile here until the new glyph is listed.
    /// Without that, a new glyph would silently fall outside the invariant and
    /// the width bug it guards against would come back unnoticed.
    #[cfg(test)]
    fn all(&self) -> [(&'static str, &'static str); 19] {
        let Glyphs {
            branch,
            ahead,
            behind,
            synced,
            gone,
            model,
            context,
            cost,
            burn,
            block,
            week,
            reset,
            added,
            removed,
            modified,
            conflict,
            stash,
            tag,
            sep,
        } = *self;
        [
            ("branch", branch),
            ("ahead", ahead),
            ("behind", behind),
            ("synced", synced),
            ("gone", gone),
            ("model", model),
            ("context", context),
            ("cost", cost),
            ("burn", burn),
            ("block", block),
            ("week", week),
            ("reset", reset),
            ("added", added),
            ("removed", removed),
            ("modified", modified),
            ("conflict", conflict),
            ("stash", stash),
            ("tag", tag),
            ("sep", sep),
        ]
    }
}

/// Visible width of a styled string: strip ANSI SGR, count chars, treat wide
/// emoji as two cells.
///
/// This lives beside the glyph table on purpose. The wide-character ranges and
/// the glyphs they must cover are one decision: a glyph added above without a
/// matching range here silently misaligns every row that contains it.
pub fn visible_len(s: &str) -> usize {
    let mut width = 0usize;
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\x1b' {
            // consume CSI ... 'm'
            for e in chars.by_ref() {
                if e == 'm' {
                    break;
                }
            }
            continue;
        }
        // zero-width joiners / variation selectors
        if ('\u{200B}'..='\u{200D}').contains(&c) || ('\u{FE00}'..='\u{FE0F}').contains(&c) {
            continue;
        }
        if is_wide(c) {
            width += 2;
        } else {
            width += 1;
        }
    }
    width
}

/// Codepoints that occupy two terminal cells: East Asian Width `W` or `F`.
fn is_wide(c: char) -> bool {
    let c = c as u32;
    WIDE.binary_search_by(|&(lo, hi)| {
        if hi < c {
            std::cmp::Ordering::Less
        } else if lo > c {
            std::cmp::Ordering::Greater
        } else {
            std::cmp::Ordering::Equal
        }
    })
    .is_ok()
}

/// Inclusive ranges of East Asian Width `W`/`F` codepoints (Unicode 15.0),
/// sorted. Unassigned gaps inside a run are folded into it; they never reach
/// the bar. Regenerate with Python's `unicodedata`: merge consecutive
/// codepoints whose `east_asian_width` is `W` or `F`, skipping category `Cn`.
#[rustfmt::skip]
const WIDE: &[(u32, u32)] = &[
    (0x1100, 0x115F), (0x231A, 0x231B), (0x2329, 0x232A), (0x23E9, 0x23EC), (0x23F0, 0x23F0),
    (0x23F3, 0x23F3), (0x25FD, 0x25FE), (0x2614, 0x2615), (0x2648, 0x2653), (0x267F, 0x267F),
    (0x2693, 0x2693), (0x26A1, 0x26A1), (0x26AA, 0x26AB), (0x26BD, 0x26BE), (0x26C4, 0x26C5),
    (0x26CE, 0x26CE), (0x26D4, 0x26D4), (0x26EA, 0x26EA), (0x26F2, 0x26F3), (0x26F5, 0x26F5),
    (0x26FA, 0x26FA), (0x26FD, 0x26FD), (0x2705, 0x2705), (0x270A, 0x270B), (0x2728, 0x2728),
    (0x274C, 0x274C), (0x274E, 0x274E), (0x2753, 0x2755), (0x2757, 0x2757), (0x2795, 0x2797),
    (0x27B0, 0x27B0), (0x27BF, 0x27BF), (0x2B1B, 0x2B1C), (0x2B50, 0x2B50), (0x2B55, 0x2B55),
    (0x2E80, 0x303E), (0x3041, 0x3247), (0x3250, 0x4DBF), (0x4E00, 0xA4C6), (0xA960, 0xA97C),
    (0xAC00, 0xD7A3), (0xF900, 0xFAD9), (0xFE10, 0xFE19), (0xFE30, 0xFE6B), (0xFF01, 0xFF60),
    (0xFFE0, 0xFFE6), (0x16FE0, 0x1B2FB), (0x1F004, 0x1F004), (0x1F0CF, 0x1F0CF),
    (0x1F18E, 0x1F18E), (0x1F191, 0x1F19A), (0x1F200, 0x1F320), (0x1F32D, 0x1F335),
    (0x1F337, 0x1F37C), (0x1F37E, 0x1F393), (0x1F3A0, 0x1F3CA), (0x1F3CF, 0x1F3D3),
    (0x1F3E0, 0x1F3F0), (0x1F3F4, 0x1F3F4), (0x1F3F8, 0x1F43E), (0x1F440, 0x1F440),
    (0x1F442, 0x1F4FC), (0x1F4FF, 0x1F53D), (0x1F54B, 0x1F54E), (0x1F550, 0x1F567),
    (0x1F57A, 0x1F57A), (0x1F595, 0x1F596), (0x1F5A4, 0x1F5A4), (0x1F5FB, 0x1F64F),
    (0x1F680, 0x1F6C5), (0x1F6CC, 0x1F6CC), (0x1F6D0, 0x1F6D2), (0x1F6D5, 0x1F6DF),
    (0x1F6EB, 0x1F6EC), (0x1F6F4, 0x1F6FC), (0x1F7E0, 0x1F7F0), (0x1F90C, 0x1F93A),
    (0x1F93C, 0x1F945), (0x1F947, 0x1F9FF), (0x1FA70, 0x1FAF8), (0x20000, 0x323AF),
];

/// Detect the glyph mode from locale/terminal + `STATUSLINE_GLYPHS` env.
/// Config overrides this at a higher layer.
pub fn detect_glyph_mode() -> GlyphMode {
    if let Ok(v) = env::var("STATUSLINE_GLYPHS") {
        match v.to_ascii_lowercase().as_str() {
            "nerd" => return GlyphMode::Nerd,
            "ascii" => return GlyphMode::Ascii,
            "unicode" => return GlyphMode::Unicode,
            _ => {}
        }
    }
    if env::var("TERM").map(|t| t == "dumb").unwrap_or(false) || !locale_is_utf8() {
        return GlyphMode::Ascii;
    }
    // Universal Unicode is the safe, font-agnostic default.
    GlyphMode::Unicode
}

/// The first set locale variable decides. None set means the "C" locale on
/// Unix (not UTF-8); Windows does not use these variables, so there an unset
/// locale says nothing and the Unicode default stands.
fn locale_is_utf8() -> bool {
    for key in ["LC_ALL", "LC_CTYPE", "LANG"] {
        if let Ok(v) = env::var(key)
            && !v.is_empty()
        {
            let v = v.to_ascii_lowercase();
            return v.contains("utf-8") || v.contains("utf8");
        }
    }
    cfg!(windows)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn none_mode_strips_color() {
        assert_eq!(paint("x", Palette::GREEN, ColorMode::None, false), "x");
    }

    #[test]
    fn truecolor_emits_rgb() {
        let s = paint("x", Palette::GREEN, ColorMode::Truecolor, false);
        assert!(s.contains("38;2;166;227;161"), "{s}");
        assert!(s.ends_with("\x1b[0m"));
    }

    #[test]
    fn ansi16_uses_fallback_code() {
        let s = paint("x", Palette::GREEN, ColorMode::Ansi16, true);
        assert!(s.contains("1;92m"), "{s}");
    }

    #[test]
    fn rgb_to_256_known_points() {
        assert_eq!(rgb_to_256(0, 0, 0), 16); // black
        assert_eq!(rgb_to_256(255, 255, 255), 231); // white cube corner
        // mid gray lands in the gray ramp
        let g = rgb_to_256(128, 128, 128);
        assert!((232..=255).contains(&g), "gray idx {g}");
    }

    #[test]
    fn visible_len_ignores_ansi_and_counts_emoji_wide() {
        assert_eq!(visible_len("\x1b[92mabc\x1b[0m"), 3);
        assert_eq!(visible_len("\u{1f525}"), 2); // 🔥
    }

    /// The old rule counted all of U+2600..U+27BF as two cells, but the
    /// glyphs the bar draws from there (✓ ⚑ ⚠) are East-Asian-Width narrow:
    /// one cell. Each one shifted a justified row by a column. CJK text in a
    /// branch name is wide and was counted as one cell.
    #[test]
    fn visible_len_follows_east_asian_width() {
        assert_eq!(visible_len("\u{2713}"), 1); // ✓
        assert_eq!(visible_len("\u{2691}"), 1); // ⚑
        assert_eq!(visible_len("\u{26a0}"), 1); // ⚠
        assert_eq!(visible_len("\u{26a1}"), 2); // ⚡ is wide
        assert_eq!(visible_len("\u{6f22}\u{5b57}"), 4); // 漢字
        assert_eq!(visible_len("\u{ac00}"), 2); // 가
    }

    /// BP-005 regression: the width ranges and the glyph table have to agree.
    /// Any glyph outside the Basic Multilingual Plane renders as two cells in
    /// practice, so it must fall inside a range `is_wide` recognises —
    /// otherwise `justify` under-counts it and every row using it drifts.
    #[test]
    fn every_wide_glyph_is_covered_by_the_width_ranges() {
        for mode in [GlyphMode::Ascii, GlyphMode::Unicode, GlyphMode::Nerd] {
            for (name, glyph) in Glyphs::for_mode(mode).all() {
                for c in glyph.chars() {
                    if c as u32 > 0xFFFF {
                        assert!(
                            is_wide(c),
                            "{mode:?} glyph {name:?} contains U+{:04X}, which renders \
                             two cells but is not in a range visible_len knows",
                            c as u32
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn glyphs_ascii_are_plain() {
        let g = Glyphs::for_mode(GlyphMode::Ascii);
        assert_eq!(g.ahead, "^");
        assert_eq!(g.sep, "|");
        assert!(g.branch.is_ascii());
    }

    // ---- env-driven detection (NO_COLOR / FORCE_COLOR / STATUSLINE_GLYPHS) ---
    //
    // Process env is global, so these tests serialize on ENV_LOCK and save/
    // restore every var they touch — without that, concurrent test threads
    // racing on the same env vars would flake unpredictably.

    use std::sync::Mutex;
    static ENV_LOCK: Mutex<()> = Mutex::new(());

    const ENV_VARS: &[&str] = &[
        "FORCE_COLOR",
        "NO_COLOR",
        "TERM",
        "COLORTERM",
        "STATUSLINE_GLYPHS",
        "LC_ALL",
        "LC_CTYPE",
        "LANG",
    ];

    /// Run `f` with exactly `vars` set (everything else in [`ENV_VARS`]
    /// removed), then restore the prior environment — guarded by [`ENV_LOCK`]
    /// so no other env-mutating test can interleave.
    fn with_env<F: FnOnce()>(vars: &[(&str, &str)], f: F) {
        let _guard = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let saved: Vec<(&str, Option<String>)> =
            ENV_VARS.iter().map(|&k| (k, env::var(k).ok())).collect();
        for &k in ENV_VARS {
            unsafe { env::remove_var(k) };
        }
        for &(k, v) in vars {
            unsafe { env::set_var(k, v) };
        }
        f();
        for (k, v) in saved {
            match v {
                Some(v) => unsafe { env::set_var(k, v) },
                None => unsafe { env::remove_var(k) },
            }
        }
    }

    #[test]
    fn no_color_disables_color() {
        with_env(&[("NO_COLOR", "1")], || {
            assert_eq!(detect_color_mode(), ColorMode::None);
        });
    }

    #[test]
    fn force_color_zero_wins_over_colorterm() {
        with_env(&[("FORCE_COLOR", "0"), ("COLORTERM", "truecolor")], || {
            assert_eq!(detect_color_mode(), ColorMode::None);
        });
    }

    #[test]
    fn force_color_wins_over_no_color() {
        with_env(&[("FORCE_COLOR", "1"), ("NO_COLOR", "1")], || {
            assert_ne!(detect_color_mode(), ColorMode::None);
        });
    }

    #[test]
    fn dumb_term_disables_color() {
        with_env(&[("TERM", "dumb")], || {
            assert_eq!(detect_color_mode(), ColorMode::None);
        });
    }

    #[test]
    fn colorterm_truecolor_wins() {
        with_env(&[("COLORTERM", "truecolor")], || {
            assert_eq!(detect_color_mode(), ColorMode::Truecolor);
        });
    }

    #[test]
    fn term_256_selects_ansi256() {
        with_env(&[("TERM", "xterm-256color")], || {
            assert_eq!(detect_color_mode(), ColorMode::Ansi256);
        });
    }

    #[test]
    fn statusline_glyphs_overrides_detection() {
        with_env(
            &[("STATUSLINE_GLYPHS", "ascii"), ("LANG", "en_US.UTF-8")],
            || {
                assert_eq!(detect_glyph_mode(), GlyphMode::Ascii);
            },
        );
        with_env(&[("STATUSLINE_GLYPHS", "nerd")], || {
            assert_eq!(detect_glyph_mode(), GlyphMode::Nerd);
        });
    }

    #[test]
    fn dumb_term_forces_ascii_glyphs() {
        with_env(&[("TERM", "dumb"), ("LANG", "en_US.UTF-8")], || {
            assert_eq!(detect_glyph_mode(), GlyphMode::Ascii);
        });
    }

    #[test]
    fn non_utf8_locale_forces_ascii_glyphs() {
        with_env(&[("LANG", "C")], || {
            assert_eq!(detect_glyph_mode(), GlyphMode::Ascii);
        });
    }

    /// No locale variable at all means the POSIX "C" locale on Unix, but on
    /// Windows locale variables are simply not how the console encoding is
    /// set — Claude Code there starts the command with none of them, and the
    /// bar fell back to ASCII on a terminal that renders Unicode.
    #[test]
    fn no_locale_vars_means_ascii_on_unix_only() {
        with_env(&[], || {
            let expected = if cfg!(windows) {
                GlyphMode::Unicode
            } else {
                GlyphMode::Ascii
            };
            assert_eq!(detect_glyph_mode(), expected);
        });
    }

    #[test]
    fn utf8_locale_selects_unicode_glyphs() {
        with_env(&[("LANG", "en_US.UTF-8")], || {
            assert_eq!(detect_glyph_mode(), GlyphMode::Unicode);
        });
    }
}
