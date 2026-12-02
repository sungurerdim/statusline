# Scope

Purpose: "give a developer using an AI coding harness one always-correct status block — live git state plus the harness's own session numbers — from a single binary with no runtime to install" (CLAUDE.md, Mission).

Done when: the binary renders every field the harness sends that the Mission names (git state, model, effort, context, cost, burn rate, rate-limit windows) on macOS, Linux and Windows, never prints a value it did not receive, fits the width the harness gives it, and `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test` and `cargo build --release` all pass.

Budget: units ≤ 4 · deps ≤ 4 · docs ≤ 65 KB

Rules reviewed: 2026-12-02 (dc1c7ee)

| Unit | Tier | Serves | Evidence |
|---|---|---|---|
| src | T0 | the binary: config, git, render, theme, model, entry point | `src/main.rs` is the only entry point (Cargo.toml has no `[lib]`) |
| src/input | T0 | harness stdin JSON → normalized data | imported by `src/main.rs` (`input::from_stdin`) |
| tests | T0 | end-to-end binary tests and the README benchmark | `tests/cli.rs`, `tests/bench.rs` run `CARGO_BIN_EXE_statusline` |

Dependencies kept: `serde` (derive for typed config), `serde_json` (harness payload), `toml` (config file). Each replaces a hand-written parser; none is replaceable by `std`.
