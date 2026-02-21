# FTK — Architecture

## Data Flow

```
Claude Code (AI assistant)
    │
    ▼  shell finds ~/.ftk/shims/flutter (first in PATH)
    │
    ├─ FTK_ENABLED=1? (set in settings.json env)
    │   ├─ No  → passthrough to real flutter binary (terminal use)
    │   └─ Yes → exec ftk flutter <args>
    │
    ▼
 ftk binary
    │
    ├─ 1. Parse command args
    ├─ 2. Find matching filter in FilterRegistry
    ├─ 3. Execute original command (spawn subprocess with _FTK_ACTIVE=1)
    │      └─ _FTK_ACTIVE=1 tells the shim to passthrough (no recursion)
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
├── tracking.rs          SQLite metrics storage
├── config.rs            TOML config loading
├── init.rs              Shim installation + settings.json patching
├── gain.rs              Savings analytics display
├── discover.rs          Session history analysis
├── categories.rs        Shared command categorization
├── output.rs            Terminal formatting utilities
└── filters/
    ├── mod.rs           CommandFilter trait + FilterRegistry
    ├── common.rs        Shared utilities (strip_ansi, dedup, etc.)
    ├── analyze_common.rs Shared analyze parsing logic
    ├── test_common.rs   Shared test parsing logic
    ├── pub_common.rs    Shared pub parsing logic
    ├── flutter_build.rs
    ├── flutter_test.rs
    ├── flutter_analyze.rs
    ├── flutter_doctor.rs
    ├── flutter_pub.rs
    ├── dart_analyze.rs
    ├── dart_test.rs
    ├── dart_pub.rs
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

## Shim Integration

FTK uses **PATH shims** — shell scripts in `~/.ftk/shims/` placed before the real `flutter`/`dart` binaries in PATH. Two environment variables control activation:

| Variable | Set by | Purpose |
|----------|--------|---------|
| `FTK_ENABLED=1` | `settings.json` env section | Only activate shims in Claude Code sessions |
| `_FTK_ACTIVE=1` | `runner.rs` (on child process) | Prevent infinite recursion |

This approach replaces the earlier PreToolUse hook system, avoiding a [Claude Code bug](https://github.com/anthropics/claude-code/issues/15897) where multiple hooks with `updatedInput` silently overwrite each other. PATH shims also guarantee zero coupling with RTK, which uses its own independent hook.
