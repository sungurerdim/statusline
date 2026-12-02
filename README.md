# statusline

[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

A fast, harness-independent terminal statusline — one small binary that renders a
rich, color-coded status block from whatever your AI coding harness (Claude Code,
Cursor CLI, …) sends on stdin, plus live git state.

No runtime, no Node, no `ccusage` subprocess. Pure Rust, one static binary.

```
⌥ slcmp:main △1  ·  ◉ Opus 4.8 high  ·  ◔ 214K 22%
+1 −0 · ~1 +1 −0 · $15.26 🔥20.63/h · 5h 68% ↻2h5m · 7d 41% ↻6d22h
```

Row 1 — repo:branch + ahead/behind (✓ when clean and fully synced, ✗ when the
upstream branch is gone; a detached HEAD shows its short commit), model +
reasoning effort, context window %.
Row 2 — uncommitted line diff, working-tree file changes, session cost + burn
rate, and the 5-hour / 7-day rate-limit windows with reset countdowns.

Rows wrap between segments to fit the terminal width Claude Code passes in
`COLUMNS`, so nothing is cut mid-segment.

## Why

Built to replace an older Go statusline and to fix what the ecosystem's tools miss:

- **Everything from stdin — no price table of its own.** Cost, context %, rate
  limits and reasoning effort are the harness's own numbers, shown as received.
  Claude Code's `total_cost_usd` is its own client-side estimate at list price
  (it can differ from your bill); this tool adds no second estimate on top, so
  it cannot drift from what the harness reports.
- **Realistic burn rate.** `$/hr` is computed over *active API time*, not wall
  clock, so idle time (reading, typing, local tools running) doesn't dilute it
  (configurable).
- **Git that reflects reality.** The `+/−` line diff is the live uncommitted diff
  vs `HEAD` — it clears the moment you commit. A green `✓` shows only when every
  part of the claim was measured: clean tree (untracked files scanned), upstream
  alive, nothing to push or pull.
- **Adaptive input.** A single parser pulls each field from any of several known
  JSON shapes (Claude Code, Cursor CLI, and other harnesses' proposed schemas),
  using whatever is present and omitting what isn't — no per-harness build.
- **Cheap.** One `git status` (with `--no-optional-locks`, so it never writes a
  lock), a second `git diff` only when the tree is dirty, no temp files, no disk
  writes. Measured with the bench test (10-file repo, 80 renders, p50):

  | Build | Binary | Dirty tree | Clean tree |
  |---|---|---|---|
  | v0.2.1, platform not recorded | 493 KB | ~14.6 ms | ~9.2 ms |
  | 0.3.0-dev, Windows 11 x86_64 (2026-12-02) | 457 KB | 47.2 ms | 24.9 ms |

  On Windows process start-up dominates: each `git` spawn costs far more than
  on Unix. Reproduce on any platform with
  `cargo test --release --test bench -- --ignored --nocapture`.

## Old vs new

Same input, old Go `cco-statusline` vs this:

```
OLD  slcmp:main
     △ 1 ▽ 0 · mod 1 · add 1 · del 0 · mv 0
     sungur · CC 2.1.210 · Opus 4.8 · 214K 21%

NEW  ⌥ slcmp:main △1  ·  ◉ Opus 4.8 high  ·  ◔ 214K 22%
     +1 −0 · ~1 +1 −0 · $15.26 🔥20.63/h · 5h 68% ↻2h5m · 7d 41% ↻6d22h
```

The Go figures below are the original 2026-07 measurement and were **not**
re-run; the Rust figures are the v0.2.1 bench row above. Treat the perf row as
"same machine, different fixture", not a strict head-to-head. The
old CPU-per-100-renders figure is dropped: the script that produced it is gone
and nothing in the repo reproduces it, so quoting it would be unverifiable.

| | Old (Go) | New (Rust) |
|---|---|---|
| Binary size | 2.0 MB | **493 KB** (~4.1× smaller) |
| Wall / render | ~10.8 ms | **~9.2 ms** clean tree / ~14.6 ms dirty |
| git subprocesses | 3–4 per render | **1** (+1 diff only when dirty) |
| Session cost $ | ✗ | ✓ |
| Burn rate ($/hr, idle-excluded) | ✗ | ✓ |
| 5h / 7d rate limits + reset countdown | ✗ | ✓ |
| Uncommitted line diff (clears on commit) | ✗ (showed file counts only) | ✓ |
| "Synced with remote" ✓ marker | ✗ | ✓ |
| Reasoning effort | ✗ | ✓ |
| Configurable (layout/glyphs/color/burn/segments) | ✗ | ✓ (TOML) |
| Harness-adaptive input | ✗ (fixed schema) | ✓ |
| Glyph auto-detect (Nerd/Unicode/ASCII) + `NO_COLOR` | partial | ✓ |

## Install

Download the archive for your platform from the
[releases page](https://github.com/sungurerdim/statusline/releases), check it
against `SHA256SUMS` (published from 0.3.0 on), and put the binary at `~/.claude/statusline`
(`statusline.exe` on Windows). Or build it:

```bash
cargo build --release
cp target/release/statusline ~/.claude/statusline        # macOS, Linux
cp target/release/statusline.exe ~/.claude/statusline.exe  # Windows (Git Bash)
```

`statusline --version` prints the installed version; `statusline --help` lists
the config paths and environment variables.

Point your harness at it. For **Claude Code**, in `~/.claude/settings.json`:

```json
"statusLine": {
  "type": "command",
  "command": "~/.claude/statusline",
  "padding": 0,
  "refreshInterval": 3
}
```

`refreshInterval` (seconds) keeps time-based bits (reset countdowns) and git
state fresh while the session is idle — e.g. right after you commit or push.

On **Windows** the same `command` works: Claude Code runs it through Git Bash
(or PowerShell when Git Bash is absent), and both resolve
`~/.claude/statusline` to `statusline.exe`. Keep forward slashes in the path.

Rows are fitted to `COLUMNS` minus the 4 columns Claude Code keeps for its own
spacing. A non-zero `padding` takes another 2 × `padding` columns that the
binary cannot see, so keep `padding` at 0 or rows may wrap in the terminal.

**Cursor CLI** uses the same Claude-Code-compatible stdin JSON, so the same
command works. In a plain shell / tmux with no harness JSON (stdin a terminal
or empty), it renders a git-only line at once.

## Configuration

Optional TOML, first found wins:

1. `./.statusline.toml` (per project)
2. `~/.claude/statusline.toml` (or `$CLAUDE_CONFIG_DIR/statusline.toml`)
3. `~/.config/statusline/config.toml` (or `$XDG_CONFIG_HOME/...`)

`~` is `HOME`, or `USERPROFILE` where `HOME` is unset (Windows PowerShell).

Every option is documented in [`statusline.example.toml`](statusline.example.toml).
Highlights: `layout = "multi" | "single"`, `glyphs = "auto" | "nerd" | "unicode" |
"ascii"`, `color`, `burn = "api" | "wall" | "off"`, per-`[segments]` toggles, and
`[git]` untracked/tag options. A misspelled key or value is reported on stderr
and the defaults apply.

Environment variables:

| Variable | Effect |
|---|---|
| `STATUSLINE_LAYOUT`, `STATUSLINE_GLYPHS` | Override `layout` / `glyphs` from the file (case-insensitive; an invalid value is reported and ignored) |
| `NO_COLOR`, `FORCE_COLOR` | Turn colour off / on when the file leaves `color = "auto"`; an explicit `color` in your own file wins, as [no-color.org](https://no-color.org/) asks |
| `COLUMNS` | Row width (Claude Code sets it); unset means no wrapping |

## Harness support

| Harness | Status |
|---|---|
| Claude Code | Full — all fields |
| Cursor CLI | Same stdin schema — whatever fields it provides |
| Generic shell / tmux | git-only (no session cost/context outside a harness) |
| Codex / Gemini CLI / Crush / OpenCode | Not yet — as of the 2026-07 survey in [`docs/`](docs/statusline-competitive-landscape.md) they don't run command-backed statuslines (fixed-enum or none). The adaptive parser is ready for their proposed schemas once shipped. |

Cost/context/rate-limit data only exists inside a harness that produces it; this
tool faithfully shows whatever it receives and omits the rest — it never prints
made-up values.

## Platform support

| Platform | Status |
|---|---|
| macOS (arm64, x86_64) | Supported — release archives up to v0.2.1; the CI workflow is defined for it but does not run while GitHub Actions is off |
| Linux (x86_64) | Supported — release archives up to v0.2.1; the CI workflow is defined for it but does not run while GitHub Actions is off |
| Windows (x86_64) | Supported — release archives up to v0.2.1; 0.3.0-dev passes the full gate locally on Windows 11 |

Requires `git` on `PATH` and Rust **1.88+** to build (edition 2024; declared in
the `rust-version` field and checked by the MSRV job in the CI workflow).

The only platform-specific code is how a stalled `git` subprocess is terminated
on the 2-second timeout path — `kill` on Unix, `taskkill` on Windows. Everything
else is portable `std`.

## License

MIT
