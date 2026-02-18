# FTK — Architecture

## Data Flow

```
Claude Code (AI assistant)
    │
    ▼  PreToolUse:Bash hook fires
    │
    ├─ rtk-rewrite.sh (handles git, cargo, docker, etc.)
    │   └─ flutter/dart commands: exits 0 (no rewrite, passes through)
    │
    └─ ftk-rewrite.sh (handles flutter, dart, build_runner ONLY)
        └─ Rewrites: "flutter test" → "ftk flutter test"
            │
            ▼
         ftk binary
            │
            ├─ 1. Parse command args
            ├─ 2. Find matching filter in FilterRegistry
            ├─ 3. Execute original command (spawn subprocess)
            ├─ 4. Capture stdout + stderr + exit code
            ├─ 5. Apply filter: compress output
            ├─ 6. Record metrics in SQLite
            ├─ 7. Print compressed output to stdout
            └─ 8. Exit with original exit code
```

## Module Overview

```
src/
├── main.rs              Entry point, argv dispatch
├── cli.rs               Help text and usage
├── runner.rs            Command execution (spawn + capture)
├── token.rs             Token counting heuristic
├── tracking.rs          SQLite metrics storage
├── config.rs            TOML config loading
├── init.rs              Hook installation logic
├── gain.rs              Savings analytics display
├── discover.rs          Session history analysis
├── output.rs            Terminal formatting utilities
└── filters/
    ├── mod.rs           CommandFilter trait + FilterRegistry
    ├── common.rs        Shared utilities (strip_ansi, dedup, etc.)
    ├── flutter_build.rs
    ├── flutter_test.rs
    ├── flutter_analyze.rs
    ├── dart_analyze.rs
    ├── dart_test.rs
    ├── flutter_doctor.rs
    ├── flutter_pub.rs
    └── build_runner.rs
```

## Key Types

### `CommandFilter` trait (`src/filters/mod.rs`)

Every command filter implements this trait:
- `name()` — human-readable identifier (e.g., "flutter test")
- `matches(cmd_parts)` — returns true if this filter handles the command
- `compress(stdout, stderr, exit_code)` → `FilterResult`

### `FilterRegistry` (`src/filters/mod.rs`)

Holds all registered filters. `find_filter(cmd_parts)` returns the first matching filter (order matters).

### `FilterResult` (`src/filters/mod.rs`)

Returned by `compress()`:
- `output` — compressed text for the AI
- `input_tokens` — original byte count
- `output_tokens` — compressed byte count
- `success` — whether the command succeeded

### `CommandOutput` (`src/runner.rs`)

Returned by `execute()`:
- `stdout`, `stderr` — captured output
- `exit_code` — process exit code
- `exec_time_ms` — execution duration

## Compression Strategies

Each filter applies a combination of these strategies:

1. **Intelligent Filtering** — strip noise (progress bars, ANSI codes, boilerplate)
2. **Result Grouping** — aggregate similar items (e.g., "15 info, 3 warnings, 1 error")
3. **Strategic Truncation** — keep errors and actionable info, strip success details
4. **Deduplication** — collapse repeated messages with counts

## Storage

- **Metrics DB**: `$DATA_DIR/ftk/history.db` (SQLite)
  - macOS: `~/Library/Application Support/ftk/`
  - Linux: `~/.local/share/ftk/`
  - Windows: `%APPDATA%/ftk/`
- **Config**: `$CONFIG_DIR/ftk/config.toml` (TOML)
  - macOS: `~/Library/Application Support/ftk/`
  - Linux: `~/.config/ftk/`
  - Windows: `%APPDATA%/ftk/`

## Hook Integration

The hook script (`hooks/ftk-rewrite.sh`) is installed to `~/.claude/hooks/` and registered in `~/.claude/settings.json` as a PreToolUse:Bash hook. It reads the command from JSON stdin, pattern-matches flutter/dart commands, and rewrites them to use the `ftk` prefix. Non-matching commands pass through unchanged.

Both FTK and RTK hooks can coexist because they match non-overlapping command sets.
