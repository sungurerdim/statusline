//! statusline — fast, harness-independent terminal statusline.
//!
//! Reads harness input (Claude Code / Cursor CLI JSON) on stdin, normalizes it,
//! collects git state, and renders a configurable status block to stdout.

mod config;
mod git;
mod input;
mod model;
mod render;
mod theme;

use config::Config;
use render::{RenderCtx, SegmentFlags};
use std::io::{IsTerminal, Read};
use theme::Glyphs;

/// The harness payload, or nothing. A terminal on stdin means no harness is
/// piping one (a shell prompt calling the binary): reading would block until
/// the user typed EOF, so the bar renders git-only straight away instead.
fn read_input(mut stdin: impl Read, is_terminal: bool) -> String {
    let mut raw = String::new();
    if !is_terminal {
        // Non-fatal: if stdin can't be read we proceed with empty input.
        let _ = stdin.read_to_string(&mut raw);
    }
    raw
}

fn main() {
    let stdin = std::io::stdin();
    let is_terminal = stdin.is_terminal();
    let raw = read_input(stdin, is_terminal);

    let cfg = Config::load();
    let mut data = input::from_stdin(&raw);

    // Generic/shell mode: no harness JSON → anchor on the real working dir so
    // git runs in the right place and the repo name is meaningful.
    if data.cwd.is_none()
        && let Ok(dir) = std::env::current_dir()
    {
        if data.project_name.is_none() {
            data.project_name = dir.file_name().and_then(|n| n.to_str()).map(str::to_string);
        }
        data.cwd = dir.to_str().map(str::to_string);
    }

    data.git = git::collect(
        data.cwd.as_deref(),
        cfg.git_options(),
        data.project_name.as_deref(),
    );

    let ctx = RenderCtx {
        color: cfg.color_mode(),
        glyphs: Glyphs::for_mode(cfg.glyph_mode()),
        layout: cfg.layout(),
        segments: SegmentFlags {
            git: cfg.segments.git,
            model: cfg.segments.model,
            context: cfg.segments.context,
            lines: cfg.segments.lines,
            changes: cfg.segments.changes,
            cost: cfg.segments.cost,
            block: cfg.segments.block,
            week: cfg.segments.week,
        },
        burn: cfg.burn_mode(),
        max_width: cfg.max_width(),
    };

    println!("{}", render::render(&data, &ctx));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Stands in for an interactive terminal: any read blocks forever there.
    struct NeverRead;
    impl Read for NeverRead {
        fn read(&mut self, _: &mut [u8]) -> std::io::Result<usize> {
            panic!("stdin was read although it is a terminal");
        }
    }

    #[test]
    fn a_terminal_on_stdin_is_not_read() {
        assert_eq!(read_input(NeverRead, true), "");
    }

    #[test]
    fn a_pipe_on_stdin_is_read_whole() {
        assert_eq!(read_input(&b"{\"a\":1}"[..], false), "{\"a\":1}");
    }
}
