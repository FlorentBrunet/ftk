# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Project

FTK (Flutter Token Killer) — Rust CLI proxy that compresses Flutter/Dart command output for LLM token savings. Complementary to RTK (handles flutter, dart, build_runner only).

## Commands

```bash
cargo build              # Build
cargo test               # Run all tests
cargo test filters       # Run filter tests only
cargo test token         # Run a specific test module
cargo clippy             # Lint (must pass with no warnings)
cargo fmt --check        # Check formatting
cargo fmt                # Auto-format
cargo insta review       # Review snapshot test changes
bash -n hooks/ftk-rewrite.sh  # Validate hook script syntax
```

## Architecture

- **Hook system**: `hooks/ftk-rewrite.sh` is a Claude Code PreToolUse hook that rewrites `flutter/dart` commands to `ftk flutter/dart`. Registered in `~/.claude/settings.json`.
- **Filter pipeline**: `src/filters/mod.rs` defines the `CommandFilter` trait. Each filter matches a command pattern and compresses its output. `FilterRegistry` holds all filters; first match wins.
- **Execution flow**: `main.rs` dispatches by first arg (`flutter`/`dart` → `run_filtered`, meta commands → dedicated modules). `runner.rs` spawns the real command and captures output. The matching filter compresses it. `tracking.rs` records metrics in SQLite.
- **Adding a filter**: see `docs/FILTERS.md` for the step-by-step guide.

## Key Files

- `src/filters/mod.rs` — `CommandFilter` trait, `FilterResult`, `FilterRegistry`
- `src/filters/common.rs` — shared utilities (strip_ansi, dedup, etc.)
- `src/runner.rs` — command execution engine
- `src/tracking.rs` — SQLite metrics storage
- `hooks/ftk-rewrite.sh` — Claude Code hook script

## Conventions

- Filters are in `src/filters/<command_name>.rs`, one per command
- Fixture files for testing go in `fixtures/`
- Snapshot tests use `insta` crate
- Release profile uses LTO + strip for small binaries
- `#![allow(dead_code)]` at crate root during development (remove before v0.1 release)
