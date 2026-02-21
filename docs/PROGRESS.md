# FTK — Progress

## Current Phase: Phase 5 — Release Engineering

### Step 1.1: Capture `flutter analyze` fixture files ✅

**Completed**: 2026-02-18

Created 8 synthetic fixture files based on the Dart SDK `error_formatter.dart` output format:

| File | Scenario |
|------|----------|
| `flutter_analyze_clean.txt` | No issues (exit 0) |
| `flutter_analyze_issues.txt` | 10 mixed issues: 4 info, 3 warning, 3 error |
| `flutter_analyze_errors_only.txt` | 4 errors only |
| `flutter_analyze_warnings_infos.txt` | 6 issues: 3 info, 3 warning, no errors |
| `flutter_analyze_ansi.txt` | Same as issues with real ANSI escape bytes |
| `flutter_analyze_empty.txt` | Empty output (edge case) |
| `flutter_analyze_single_issue.txt` | 1 error, singular summary |
| `flutter_analyze_many_issues.txt` | 29 issues with duplicates for dedup testing |

Added 9 smoke tests in `src/filters/flutter_analyze.rs` validating fixture loading and no-panic behavior.

**Key files modified**:
- `fixtures/flutter_analyze_*.txt` (8 files created)
- `src/filters/flutter_analyze.rs` (smoke tests added)
- `fixtures/.gitkeep` (deleted)

### Step 1.2: Implement `FlutterAnalyzeFilter` compression logic ✅

**Completed**: 2026-02-18

First real (non-passthrough) filter. Compression algorithm:
- Strip ANSI codes, parse issue lines (split on `•` separator)
- Group and deduplicate by `(severity, rule, message)`
- Summary line: `flutter analyze: 3 errors, 2 warnings, 4 info`
- Issues sorted: errors first, then warnings, then info
- Column numbers stripped, locations listed or truncated (errors always listed)
- Defensive passthrough on unparseable output
- `success` derived from `exit_code`

17 tests covering: clean, mixed issues, ordering, errors-only, warnings/infos, ANSI transparency, empty input, single issue, dedup count, dedup locations, stderr, exit codes, compression ratio, column stripping, parsing, malformed lines.

**Key files modified**:
- `src/filters/flutter_analyze.rs` (full rewrite: compression logic + 17 tests)

### Step 1.3: Snapshot tests with insta ✅

**Completed**: 2026-02-18

Added 7 `insta::assert_snapshot!()` tests locking down the exact compressed output for each fixture scenario (clean, mixed issues, errors only, warnings/infos, single issue, many issues with dedup, stderr). Snapshots stored in `src/filters/snapshots/`.

**Key files modified**:
- `src/filters/flutter_analyze.rs` (7 snapshot tests added)
- `src/filters/snapshots/*.snap` (7 snapshot files auto-generated)

### Step 1.4: Implement `ftk init` (install hook + patch settings.json) ✅

**Completed**: 2026-02-18

Implements `ftk init` (local) and `ftk init --global` for hook installation:

1. **Embeds hook script** at compile time via `include_str!("../hooks/ftk-rewrite.sh")`
2. **Writes hook** to `<base>/hooks/ftk-rewrite.sh` with executable permission (0o755)
3. **Patches `settings.json`** to register FTK in `hooks.PreToolUse` array
   - Atomic write (temp file + rename) for safety
   - Remove-then-re-add strategy: always removes existing FTK entries before adding, enabling path updates on re-init
   - Idempotent: compares result with original settings, skips write if unchanged
   - Preserves existing entries (RTK, etc.)

Edge cases handled: no settings.json, no hooks key, malformed JSON (returns error), coexistence with RTK.

8 tests covering: hook installation + permissions, fresh settings creation, RTK coexistence, idempotency, missing hooks key, FTK detection, malformed JSON, uninstall placeholder.

**Key files modified**:
- `src/init.rs` (full rewrite: install_hook, patch_settings, is_ftk_entry, is_ftk_hook_registered + 8 tests)

### Step 1.5: End-to-end test: `ftk flutter analyze` produces compressed output ✅

**Completed**: 2026-02-19

First integration tests validating the full pipeline: CLI dispatch → command execution → filter compression → tracking → output.

**Approach**: fake `flutter` shell script (outputs fixture content via `cat` from companion files) + PATH manipulation + HOME isolation for SQLite DB. Zero production code changes.

7 tests:
- `test_clean_output` — clean fixture → "flutter analyze: ok", exit 0
- `test_issues_compressed` — mixed issues → summary + grouped errors/warnings/info, exit 2
- `test_errors_only` — 4 errors → "flutter analyze: 4 errors", exit 2
- `test_empty_output` — empty → empty stdout, exit 0
- `test_compression_ratio` — many issues → output shorter than input
- `test_stderr_included` — stderr → `[stderr]` section in output
- `test_version_flag` — `ftk --version` → starts with "ftk "

**Key files modified**:
- `tests/integration/main.rs` (created: 7 tests + 2 helpers)
- `tests/integration/.gitkeep` (deleted)

## Phase 1 Complete ✅

All 5 steps of Phase 1 are done. The first filter (`flutter analyze`) works end-to-end with real token savings.

## Phase 2: Core Filters

### Step 2.1: `FlutterTestFilter` — parse summary line, extract failures ✅

**Completed**: 2026-02-19

Second filter, compressing `flutter test` expanded-reporter output. State machine parser with `Scanning`/`CollectingFailure` states.

**Compression strategy**:
- Strip progress lines, package stack frames, re-run hints, chain-stack-traces notices
- Keep: summary line with counts + duration, FAIL blocks with test name + Expected/Actual + first app stack frame
- All passed: `flutter test: 5 passed (00:05)` (1 line)
- With failures: summary + FAIL blocks with Essential info only
- Defensive passthrough on unparseable output

7 fixture files covering: all passed, failures (Expected/Actual), with skipped, all failed (incl. timeout), mixed (pass+skip+fail), empty (no tests ran), single failure (multi-line Expected/Actual + chain-stack-traces notice).

27 tests: 20 unit tests + 7 snapshot tests.

**Key files modified**:
- `src/filters/flutter_test.rs` (full rewrite: compression logic + state machine parser + 27 tests)
- `fixtures/flutter_test_*.txt` (7 files created)
- `src/filters/snapshots/*flutter_test*` (7 snapshot files)

### Step 2.2: `DartTestFilter` — same strategy as flutter test ✅

**Completed**: 2026-02-19

Implemented `DartTestFilter` by extracting shared Dart test runner parsing logic into `test_common.rs`. Both `FlutterTestFilter` and `DartTestFilter` are now thin wrappers delegating to `compress_test_output()`, differing only in the command prefix.

**Refactoring**:
- Extracted all parsing logic (regexes, structs, state machine, formatters) from `flutter_test.rs` into `test_common.rs` with `pub(super)` visibility
- `format_summary()` parameterized with `command_prefix: &str` instead of hardcoded `"flutter test"`
- `compress_test_output()` consolidates the full compression pipeline — each filter's `compress()` is a one-line delegation
- ANSI stripping now applied to stderr as well (Omnia feedback)

12 tests for dart_test: 10 unit + 2 snapshot. Zero regression on flutter_test (25 tests unchanged). 2 shared tests in test_common.

**Key files modified**:
- `src/filters/test_common.rs` (created: shared parsing module, 2 tests)
- `src/filters/flutter_test.rs` (refactored to thin wrapper, 25 tests)
- `src/filters/dart_test.rs` (implemented: compress + 12 tests)
- `src/filters/mod.rs` (added `mod test_common`)
- `fixtures/dart_test_all_passed.txt` (created)
- `fixtures/dart_test_failures.txt` (created)
- `src/filters/snapshots/*dart_test*` (2 snapshot files)

### Step 2.3: `FlutterBuildFilter` — strip build logs, keep status + errors ✅

**Completed**: 2026-02-19

Third filter, compressing `flutter build` output. Line-by-line regex classifier with 17 `LazyLock` patterns that strips Gradle task noise (50-200 lines), Xcode phases, downloads, deprecation warnings, CMake lines, and build tips.

**Compression strategy**:
- Strip: `> Task :` lines, deprecation/download/Note/Kotlin warnings, Xcode build phases, CMake lines, greeting, status messages, tips/upgrade notices, actionable tasks summary
- Keep: build result (SUCCESS/FAILED), artifact path + size + inferred target (apk/web/ios/etc.), build duration (from Gradle summary or web compile timing), compilation errors with context (capped at 15), FAILURE block (Where + What went wrong)
- Unknown failure (exit!=0, no patterns matched): last 10 lines
- Passthrough: no build markers detected and exit==0

**Data structure**: `BuildResult` with target (`&'static str`), artifact path/size/duration, errors (capped), failure block, success flag, total error count.

7 fixture files: APK success, APK failure, web success, iOS failure, Gradle noise (50+ tasks), compile errors (16 errors for cap testing), empty.

30 tests: 23 unit + 7 snapshot. Omnia feedback integrated: `infer_target` returns `&'static str`, tail collection optimized with `.rev().take()`, parameter renamed for clarity.

**Key files modified**:
- `src/filters/flutter_build.rs` (full rewrite: 17 regex patterns + BuildResult + parser + formatter + 30 tests)
- `fixtures/flutter_build_*.txt` (7 files created)
- `src/filters/snapshots/*flutter_build*` (7 snapshot files)

### Step 2.4: `BuildRunnerFilter` — strip [INFO]/[FINE], keep summary + errors ✅

**Completed**: 2026-02-19

Fourth filter, compressing `dart run build_runner build` output. 2-state machine parser (Scanning/CollectingContext) that strips `[INFO]` and `[FINE]` log noise while preserving the summary line, `[SEVERE]` blocks with multi-line context, and `[WARNING]` blocks with multi-line context.

**Compression strategy**:
- Strip: all `[INFO]` lines except final summary, all `[FINE]` lines, progress elapsed lines
- Keep: summary line (`Succeeded/Failed after Xs with N outputs (M actions)`), `[SEVERE]` blocks with context (capped at 10), `[WARNING]` blocks with context (capped at 10)
- Output format: `build_runner: SUCCESS 2 outputs (7 actions) [6.4s]` or `build_runner: FAILED [2.1s]` + error blocks
- Passthrough: no log prefixes detected and exit==0
- Failure fallback: show last 10 lines when failed without specific SEVERE blocks

**Data structure**: `BuildRunnerResult` with `Option<bool>` succeeded, duration, outputs/actions counts, severe/warning blocks with caps, `has_any_marker` flag (Omnia feedback: avoids redundant line iteration).

7 fixture files: cached success, full build with progress, single SEVERE failure, multiple SEVERE + WARNING, success with warnings, verbose with [FINE], empty.

31 tests: 24 unit + 7 snapshot. Omnia feedback integrated: removed unused `PROGRESS_RE`, added `has_any_marker` to avoid double iteration, renamed `MAX_WARNINGS` → `MAX_WARNING_BLOCKS`, improved failure fallback logic.

**Key files modified**:
- `src/filters/build_runner.rs` (full rewrite: 2-state parser + formatter + 31 tests)
- `fixtures/build_runner_*.txt` (7 files created)
- `src/filters/snapshots/*build_runner*` (7 snapshot files)

### Step 2.5: `DartAnalyzeFilter` — same strategy as flutter analyze ✅

**Completed**: 2026-02-19

Implemented `DartAnalyzeFilter` by extracting shared Dart analyzer parsing logic into `analyze_common.rs`, following the `test_common.rs` pattern from step 2.2. Both `FlutterAnalyzeFilter` and `DartAnalyzeFilter` are now thin wrappers delegating to `compress_analyze_output()`, differing only in the command prefix.

**Refactoring**:
- Extracted all parsing logic (Severity, AnalyzeIssue, IssueGroup, BULLET_SEP, parsing/grouping/formatting functions) into `analyze_common.rs` with `pub(super)` visibility
- `format_summary()` parameterized with `command_prefix: &str` instead of hardcoded `"flutter analyze"`
- `compress_analyze_output()` consolidates the full pipeline — each filter's `compress()` is a one-line delegation
- Location deduplication after column stripping (Omnia feedback: prevents duplicate locations wasting tokens)

13 new tests for dart_analyze (11 unit + 2 snapshot), 3 shared tests in analyze_common. Zero regression on flutter_analyze (21 tests unchanged).

**Key files modified**:
- `src/filters/analyze_common.rs` (created: shared parsing module, 3 tests)
- `src/filters/flutter_analyze.rs` (refactored to thin wrapper, 21 tests)
- `src/filters/dart_analyze.rs` (implemented: compress + 13 tests)
- `src/filters/mod.rs` (added `mod analyze_common`)
- `fixtures/dart_analyze_clean.txt` (created)
- `fixtures/dart_analyze_issues.txt` (created)
- `src/filters/snapshots/*dart_analyze*` (2 snapshot files)

### Step 2.6: Fixture files for each filter (review completeness) ✅

**Completed**: 2026-02-19

Audit checkpoint confirming all Phase 2 filters have adequate fixture coverage. No code changes — fixtures were created incrementally during steps 2.1–2.5.

**Fixture inventory (33 files, all referenced by tests)**:

| Filter | Dedicated | Shared | Total | Scenarios |
|--------|-----------|--------|-------|-----------|
| flutter_analyze | 8 | 0 | 8 | clean, mixed, errors-only, warnings/infos, ANSI, empty, single, many (dedup) |
| dart_analyze | 2 | 0 | 2 | clean, mixed (shared logic tested by flutter_analyze's 8) |
| flutter_test | 7 | 0 | 7 | all-passed, failures, skipped, all-failed, mixed, empty, single-failure |
| dart_test | 2 | 2 | 4 | all-passed, failures + shared: with_skipped, empty |
| flutter_build | 7 | 0 | 7 | apk success/failure, web success, ios failure, gradle noise, compile errors, empty |
| build_runner | 7 | 0 | 7 | cached success, full build, single SEVERE, multiple SEVERE, warnings, verbose, empty |

**Findings**: no gaps, no orphaned fixtures, no missing scenarios. 160 tests pass. Stub filters (flutter_doctor, flutter_pub) will get fixtures in Phase 3.

### Step 2.7: Update hook script with all patterns ✅

**Completed**: 2026-02-19

Synchronized hook script patterns with implemented filters and fixed a registry ordering bug.

**Hook script changes** (`hooks/ftk-rewrite.sh`):
- Reordered elifs: specific patterns (`dart run build_runner`, `flutter pub run build_runner`) now come before general patterns (`flutter (build|test|analyze|doctor|pub)`, `dart (analyze|test)`)
- Removed `flutter run` (interactive, blocks with `Command::output()`), `flutter clean` (no filter), `dart compile` (no filter yet)
- Previously, `flutter pub run build_runner` elif was dead code (caught by `flutter pub` first)

**Registry bug fix** (`src/filters/mod.rs`):
- Moved BuildRunnerFilter before FlutterDoctorFilter and FlutterPubFilter
- FlutterPubFilter (checks 2 parts: `flutter pub`) was shadowing BuildRunnerFilter (checks 4 parts: `flutter pub run build_runner`)
- Added comment documenting the ordering constraint

**3 new registry-level tests**: build_runner via dart run, build_runner via flutter pub run (must match before flutter pub), flutter pub get.

163 tests pass (160 existing + 3 new). Clippy clean.

**Key files modified**:
- `hooks/ftk-rewrite.sh` (reordered elifs, trimmed patterns)
- `src/filters/mod.rs` (registry reordering + 3 tests)

## Phase 2 Complete ✅

All 7 steps of Phase 2 are done. Six filters with compression (flutter_analyze, dart_analyze, flutter_test, dart_test, flutter_build, build_runner) + two stubs (flutter_doctor, flutter_pub). 33 fixture files, 163 tests.

## Phase 3: Analytics and Polish

### Step 3.1: `FlutterDoctorFilter` — keep status icons + issues only ✅

**Completed**: 2026-02-19

Seventh filter, compressing `flutter doctor` output. Line-by-line section parser that strips verbose detail under passing sections while keeping all diagnostic information for non-passing sections.

**Compression strategy**:
- Strip: "Doctor summary..." header, verbose detail bullets (•) under passing [✓] sections, ultra-verbose trace lines (`[ +NNms]`), summary footer, issue context (URLs, "Run ...", "See ...")
- Keep: summary line (`flutter doctor: ok` or `flutter doctor: N issues`), all section headers ([✓]/[!]/[✗]), issue lines (✗) under non-passing sections, detail bullets (•) under non-passing sections (contain diagnostic info)
- Passthrough: `--machine` JSON output, unknown format (no section markers)

**Hook script update**: added `--android-licenses` and `--machine` skip (interactive/JSON incompatible with piped stdin/stdout).

5 fixture files: ok, issues (2 categories), verbose ok (all detail bullets), verbose issues (mixed), empty.

22 tests: 17 unit + 5 snapshot. Omnia feedback integrated: removed redundant `.clone()` on passthrough paths.

**Key files modified**:
- `src/filters/flutter_doctor.rs` (full rewrite: section parser + formatter + 22 tests)
- `fixtures/flutter_doctor_*.txt` (5 files created)
- `hooks/ftk-rewrite.sh` (added `--android-licenses` and `--machine` skip)
- `src/filters/snapshots/*flutter_doctor*` (5 snapshot files)

### Step 3.2: `FlutterPubFilter` + `DartPubFilter` — summary of changed dependencies ✅

**Completed**: 2026-02-20

Eighth and ninth filters, compressing `flutter pub` and `dart pub` output. Shared `pub_common.rs` module with line-by-line counter (simpler than state machine — no blocks to collect).

**Compression strategy**:
- Parse change symbol lines: `+` (added), `>` (upgraded), `<` (downgraded), `-` (removed), `!` (overridden)
- Detect summary line: "Changed N" / "Got dependencies" / "No dependencies changed"
- Detect availability warning: "N packages have newer versions"
- Output format: `flutter pub: 7 changed (+4 >2 -1). 1 overridden. 3 outdated`
- No changes: `flutter pub: ok` (with overridden/outdated suffixes if applicable)
- Failure: `flutter pub: FAILED` + error lines (capped at 10)
- Passthrough: no pub markers detected

**Shared module** (`pub_common.rs`):
- `compress_pub_output(stdout, stderr, exit_code, command_prefix)` — full pipeline
- `parse_pub_result(input)` — counts change symbols, detects markers
- `format_pub_summary(result, command_prefix, exit_code)` — one-line summary

**Hook script update**: added `dart pub run build_runner` specific pattern (before general `dart pub`), added `pub` to dart general pattern (`dart (analyze|test|pub)`).

7 fixture files: 5 flutter_pub (no_changes, changes, upgrade, conflict, empty) + 2 dart_pub (no_changes, changes).

9 tests in pub_common, 15 tests in flutter_pub (11 unit + 4 snapshot), 8 tests in dart_pub (6 unit + 2 snapshot). 218 total.

Omnia feedback integrated: `format_pub_summary` now shows overridden/outdated suffixes even when total changes is 0, `has_markers` set for change symbol lines, error line filtering uses `"+ "` (with space) for consistency.

**Key files modified**:
- `src/filters/pub_common.rs` (created: shared parsing module, 9 tests)
- `src/filters/flutter_pub.rs` (full rewrite: thin wrapper + 15 tests)
- `src/filters/dart_pub.rs` (created: thin wrapper + 8 tests)
- `src/filters/mod.rs` (added `mod pub_common`, `mod dart_pub`, registered DartPubFilter)
- `hooks/ftk-rewrite.sh` (added `dart pub run build_runner` + `pub` in dart pattern)
- `fixtures/flutter_pub_*.txt` (5 files created)
- `fixtures/dart_pub_*.txt` (2 files created)
- `src/filters/snapshots/*flutter_pub*` (4 snapshot files)
- `src/filters/snapshots/*dart_pub*` (2 snapshot files)

### Step 3.3: `ftk gain` — full analytics display with per-command breakdown ✅

**Completed**: 2026-02-20

Rewrote the `ftk gain` stub into a full analytics command with two modes:

**Default mode** (summary + breakdown):
- Header with totals: commands count, input/output/saved tokens, overall savings %
- Per-command breakdown table sorted by total savings (highest-impact first)
- Columns: Command, Count, Saved, Avg%, Avg time
- Commands grouped by category (first 2 words; build_runner variants unified)

**History mode** (`--history`):
- Last 20 entries with timestamps, command name, input→output tokens, savings %
- Column headers for readability

**Architecture**: Pure formatting functions (`format_summary`, `format_breakdown`, `format_history`) returning `String` for testability. `run()` orchestrates: parse flags → load config → query DB → compute → format → print.

**Key design decisions**:
- Weighted average for Avg% (total_saved / total_input per category, not mean of per-row percentages)
- Character-based truncation (not byte-based) to prevent panics on multi-byte chars
- Config `history_days` (default 90) used as time window for both modes
- Reuses `output::format_duration()` from output.rs

26 tests (all new, replacing 0 from stub). 244 total.

Omnia feedback integrated: char-based truncation, column headers in history, weighted avg%, positive savings percentage.

**Key files modified**:
- `src/gain.rs` (full rewrite: analytics + formatting + 26 tests)

### Step 3.4: `ftk config --create` — polish and test config module ✅

**Completed**: 2026-02-20

Polished the config module scaffolded in Phase 0:

- **Commented TOML template**: `default_config_toml()` returns a template with `#` comments explaining each option
- **Testability**: extracted `load_from_str(s)` for filesystem-free testing, made `config_path()` `pub(crate)`
- **Partial config support**: added `#[serde(default)]` at struct level on `TrackingConfig` and `DisplayConfig` so missing individual fields use defaults (previously only missing entire sections were handled)
- **Display polish**: `ftk config` now shows whether config file exists or uses defaults, consistent header style

10 tests (all new): default values, full/partial/empty TOML parsing, unknown keys ignored, roundtrip, comments present, config path. 254 total.

**Key files modified**:
- `src/config.rs` (refactored: extracted functions, added `#[serde(default)]`, 10 tests)

### Step 3.5: Colored terminal output for gain display ✅

**Completed**: 2026-02-20

Added ANSI color support to `ftk gain` output, making it scannable at a glance. Colors are conditional: they respect both `config.display.colors` and TTY detection (no colors when piped).

**`Style` struct** (`output.rs`):
- `Style::new(colors_config)` — enables colors only when config allows AND stdout is a TTY
- `Style::plain()` — no-op (for tests, returns strings unchanged)
- `Style::colored()` — always applies colors (`#[cfg(test)]` only)
- Methods: `bold()`, `dim()`, `green()`, `bold_green()`, `pct_color()`
- `pct_color()` thresholds: ≥70% green, ≥40% yellow, <40% red

**What gets colored in `ftk gain`**:
- Titles ("FTK Token Savings") → bold
- Separators ("═══...") → dim
- Tokens saved value + percentage → bold green
- Column headers → bold
- Avg% / Saved% columns → `pct_color` (green/yellow/red by threshold)

**Design**: No external crate dependency — uses `std::io::IsTerminal` (stable since Rust 1.70) + manual ANSI escape codes (`\x1b[1m`, `\x1b[32m`, etc.). Format functions take `&Style` parameter; tests pass `Style::plain()` to avoid ANSI codes in assertions.

8 new tests (7 in output.rs, 2 in gain.rs replacing 0). 262 total.

**Key files modified**:
- `src/output.rs` (added `Style` struct + ANSI constants + 7 tests)
- `src/gain.rs` (threaded `&Style` through format functions, updated all test calls, +2 color tests)

### Step 3.6: Token savings tracking verified across all filters ✅

**Completed**: 2026-02-20

Verification and cleanup step ensuring the token tracking pipeline works correctly end-to-end.

**Part 1 — Dead code removal**:
- Deleted `src/token.rs` (`count_tokens()` was never called — all filters compute `stdout.len() + stderr.len()` directly)
- Removed `mod token;` from `main.rs`

**Part 2 — Tracking module tests** (`tracking.rs`):
- Refactored for testability: extracted `create_schema(conn)` and `record_to_conn(conn, ...)` so tests use `Connection::open_in_memory()` (no filesystem)
- Public API `record()` unchanged — opens DB then delegates
- 7 new tests: schema creation, row storage with all 8 columns, saved_tokens computation (saturating_sub), savings_pct computation, zero input (no div-by-zero), output > input edge case, multiple records

**Part 3 — Cross-filter token accounting** (`filters/mod.rs`):
- 1 test verifying the token counting contract across all 9 filters with representative fixtures:
  - `input_tokens == stdout.len() + stderr.len()`
  - `output_tokens == output.len()`
  - `output_tokens <= input_tokens` (compression never inflates)
- Also verifies `FilterResult::passthrough` invariants

**Omnia note**: tracking::record() failures propagate via `?` and could crash the user's command. Acceptable for now; flagged for future resilience improvement.

Tests: -2 (token.rs) +7 (tracking.rs) +1 (cross-filter) = net +6. **268 total**.

**Key files modified**:
- `src/token.rs` (DELETED)
- `src/main.rs` (removed `mod token;`)
- `src/tracking.rs` (refactored + 7 tests)
- `src/filters/mod.rs` (added cross-filter token accounting test)

## Phase 3 Complete ✅

All 6 steps of Phase 3 are done. Full analytics (`ftk gain`), config management (`ftk config`), colored output, and verified token tracking across all filters.

## Phase 4: Discovery and Documentation

### Step 4.1: `ftk discover` — scan Claude Code transcripts for unoptimized commands ✅

**Completed**: 2026-02-20

Implemented `ftk discover`, which scans Claude Code session transcripts (JSONL files in `~/.claude/projects/`) for flutter/dart commands that were not intercepted by FTK, estimating missed savings.

**Architecture**:
- Serde structs for minimal JSONL parsing: `TranscriptEntry`, `Message`, `ContentBlock` (tagged enum with `#[serde(other)]` for unknown block types), `ToolInput`
- CLI flags: `--all` (scan all projects), `--since N` (days, default 30)
- mtime optimization: skip files older than cutoff before opening
- Stream-parse lines with `BufReader::lines()`, skip non-assistant entries and timestamps before cutoff

**Command detection**:
- `extract_flutter_dart_cmd()`: skip ftk-prefixed commands, strip env var prefixes, check first word is `flutter`/`dart`
- `strip_env_prefix()`: handles multiple `KEY=value` prefixes
- `command_before_pipe()`: extracts portion before `|` or `&&` for filter matching

**Shared module extraction**:
- Extracted `command_category()` from `gain.rs` into `src/categories.rs` (new file)
- Both `gain.rs` and `discover.rs` import from `categories.rs`
- 6 tests moved from gain.rs to categories.rs

**Output format**:
- "Optimizable" section (green counts): commands with available FTK filters
- "No filter yet" section (dim counts): unfiltered flutter/dart commands
- Empty states: "No Claude Code sessions found" / "FTK is catching everything!"
- Colored via `Style` (respects config + TTY detection)

**Also**: Added `6.10. Graceful degradation when tracking DB fails` to Phase 6 roadmap (Omnia feedback from step 3.6).

23 new tests: 3 serde parsing, 8 command detection, 4 scan with fixtures, 4 formatting, 2 snapshots, 2 parse_since_days. 6 tests moved from gain.rs to categories.rs. **291 total**.

**Key files modified**:
- `src/discover.rs` (full rewrite: JSONL parsing, scanning, formatting + 23 tests)
- `src/categories.rs` (NEW: shared `command_category()` + 6 tests)
- `src/gain.rs` (replaced private `command_category()` with import, removed 6 tests)
- `src/main.rs` (added `mod categories;`)
- `src/cli.rs` (updated discover help line)
- `fixtures/discover_session_*.jsonl` (3 new JSONL fixtures)
- `src/snapshots/*discover*` (2 snapshot files)

### Step 4.2: `FTK.md` for Claude instructions ✅

**Completed**: 2026-02-20

Created `templates/FTK.md`, a concise instruction file for Claude Code (modeled after RTK.md). This file tells Claude Code what FTK does, which meta commands to use, how to verify installation, and that hook-based usage is transparent.

**Structure** (mirrors RTK.md exactly):
1. Header with one-liner value proposition
2. Meta commands: `ftk gain`, `ftk discover`, `ftk proxy`
3. Installation verification: `ftk --version`, `ftk gain`, `which ftk`
4. Name collision warning (Forensic Toolkit — Omnia suggestion)
5. Hook-based usage explanation with supported commands list

No code changes — template only. Step 4.3 will wire it into `ftk init` via `include_str!()`.

**Key files modified**:
- `templates/FTK.md` (NEW: Claude Code instruction template)

### Step 4.3: Enhance `ftk init` to create FTK.md reference ✅

**Completed**: 2026-02-20

Enhanced `ftk init` to write `FTK.md` alongside the hook script and settings.json patch.

**Changes**:
- Added `FTK_MD_TEMPLATE` constant via `include_str!("../templates/FTK.md")`
- Added `install_ftk_md(base_dir) -> Result<bool>`: writes FTK.md, returns `true` on fresh install
- Updated `run()` to call `install_ftk_md` and show tip on first install: "add @FTK.md to your CLAUDE.md"
- Fixed sort stability bug in `discover.rs`: added secondary alphabetical sort to prevent HashMap-driven snapshot flakiness

3 new tests: fresh install, update (idempotent), template content validation. **294 total**.

**Key files modified**:
- `src/init.rs` (added `install_ftk_md()`, updated `run()`, +3 tests)
- `src/discover.rs` (fixed sort stability: `.then_with(|| a.category.cmp(&b.category))`)
- `src/snapshots/ftk__discover__tests__snapshot_mixed.snap` (updated for stable sort order)

### Step 4.4: Integration tests for all meta commands ✅

**Completed**: 2026-02-20

Added 13 integration tests covering all meta commands (init, gain, discover, config) plus help and error cases. Uses `ftk_meta_cmd` helper with HOME isolation via `TempDir`.

**Tests added**:
- Help & errors (3): `--help` lists all commands, no args shows help, unknown command exits 1
- Init (3): global creates files (hook + FTK.md + settings.json), global idempotent (no duplicate entries), local creates files in cwd (not HOME)
- Gain (2): empty DB shows "No commands recorded yet." for both default and `--history` modes
- Discover (2): no sessions found for both default and `--all` modes
- Config (3): shows defaults with "not found", `--create` creates config.toml with valid TOML, create idempotent

Omnia feedback integrated: local init test verifies global .claude is NOT created.

13 new integration tests. **307 total** (287 unit + 20 integration).

**Key files modified**:
- `tests/integration/main.rs` (added `ftk_meta_cmd` helper + 13 tests)

## Phase 4 Complete ✅

All 4 steps of Phase 4 are done. Discovery command, FTK.md template, init enhancement, and full integration test coverage.

## Phase 5: Release Engineering

### Step 5.1: GitHub Actions release workflow ✅

**Completed**: 2026-02-20

Created a two-stage release pipeline following RTK's proven pattern:

**File 1 — `release-please.yml`** (orchestrator):
- Triggers on push to `main`, uses `googleapis/release-please-action@v4`
- Automates version bumps in `Cargo.toml`, changelog generation, and GitHub Release creation
- When a release is created, calls the reusable `release.yml` workflow with the tag

**File 2 — `release.yml`** (build + release, reusable):
- Triggered by `workflow_call` (from release-please) or `workflow_dispatch` (manual testing)
- Build matrix with 5 targets:
  - `x86_64-apple-darwin` on `macos-latest` (cross-compile from arm64)
  - `aarch64-apple-darwin` on `macos-latest` (native)
  - `x86_64-unknown-linux-gnu` on `ubuntu-22.04` (native)
  - `aarch64-unknown-linux-gnu` on `ubuntu-22.04` (cross with `gcc-aarch64-linux-gnu`)
  - `x86_64-pc-windows-msvc` on `windows-latest` (native)
- Archives: `ftk-{target}.tar.gz` (Unix) / `.zip` (Windows)
- Release job: flattens artifacts, generates SHA256 checksums, creates GitHub Release via `softprops/action-gh-release@v2`

**Key decisions**:
- `ubuntu-22.04` for glibc 2.35 compatibility (Ubuntu 22.04+, Debian 12+, RHEL 9+)
- Checkout with `ref: ${{ inputs.tag }}` to guarantee build matches the tagged commit (Omnia feedback)
- Cross-compilation env vars set unconditionally (Cargo ignores non-matching targets) — cleaner than conditional (Omnia feedback)
- `fail-fast: false` so one target failure doesn't cancel others
- `swatinem/rust-cache@v2` with per-target key for build caching
- No strip step needed — `Cargo.toml` release profile already has `strip = true`

No code changes — workflow files only. 307 tests still pass.

**Key files modified**:
- `.github/workflows/release-please.yml` (NEW: release-please orchestrator)
- `.github/workflows/release.yml` (NEW: reusable build + release workflow)

### Step 5.2: Homebrew formula ✅

**Completed**: 2026-02-21

Added Homebrew formula support with automated tap updates on each release.

**Formula template** (`homebrew/ftk.rb.template`):
- Multi-platform support: macOS (Intel + ARM) + Linux (Intel + ARM)
- Uses `if OS.mac? && Hardware::CPU.arm?` pattern (same as RTK)
- Post-install caveats with `ftk init --global` instructions
- Smoke test: `ftk --version`

**Homebrew job** in `release.yml`:
- Runs after build job, downloads tar.gz artifacts
- Computes SHA256 checksums for each platform archive
- Generates formula via `sed` substitution from template
- Validates Ruby syntax with `ruby -c`
- Pushes to `FlorentBrunet/homebrew-ftk/Formula/ftk.rb` via `gh api`
- Uses fine-grained PAT (`HOMEBREW_TAP_TOKEN` secret) with Contents write scope

**README.md**: added Homebrew installation instructions (`brew tap FlorentBrunet/ftk && brew install ftk`).

**Prerequisites** (one-time manual setup):
1. Create `FlorentBrunet/homebrew-ftk` repo with `Formula/` directory
2. Create fine-grained PAT scoped to the tap repo
3. Add PAT as `HOMEBREW_TAP_TOKEN` secret in FTK repo

No code changes — workflow + template + docs only. 307 tests still pass.

**Key files modified**:
- `homebrew/ftk.rb.template` (NEW: formula template with placeholders)
- `.github/workflows/release.yml` (added `homebrew` job)
- `README.md` (added Homebrew install section)

### Step 5.3: Replace hook-based interception with PATH shims ✅

**Completed**: 2026-02-21

Major architectural change: replaced the Claude Code `PreToolUse` hook system with **PATH shims** — shell scripts in `~/.ftk/shims/` that intercept `flutter`/`dart` commands before the real binaries.

**Motivation**:
- Claude Code bug #15897: multiple PreToolUse entries with `updatedInput` break silently (last hook's result overwrites all others)
- Previous workaround chained FTK's hook to RTK's script, creating unwanted coupling
- PATH shims are completely independent of Claude Code's hook mechanism

**Architecture**:
- **Shim scripts** (`shims/flutter`, `shims/dart`): placed in `~/.ftk/shims/` (must be first in PATH)
- **Two-variable guard system**:
  - `FTK_ENABLED=1` (set in `settings.json` env): only activate in Claude Code sessions
  - `_FTK_ACTIVE=1` (set by `runner.rs` on child process): prevent infinite recursion
- **Auto-approval**: `permissions.allow: ["Bash(flutter *)", "Bash(dart *)"]` in settings.json (replaces hook's `permissionDecision`)

**Activation flow**:
```
Claude Code: flutter test
  → shell finds ~/.ftk/shims/flutter
  → FTK_ENABLED=1 → exec ftk flutter test
  → runner.rs spawns "flutter" with _FTK_ACTIVE=1
  → shim sees _FTK_ACTIVE=1 → passthrough to real flutter
  → FTK captures + compresses output
```

**Changes**:
- `shims/flutter`, `shims/dart` (NEW): guard scripts embedded via `include_str!`
- `src/runner.rs`: added `.env("_FTK_ACTIVE", "1")` to child process
- `src/init.rs` (MAJOR REWRITE): `install_shims()`, `add_ftk_env()`, `add_ftk_permissions()`, `remove_ftk_hooks()` (migration), `run_uninstall()`
- `tests/integration/main.rs`: updated init tests (shims, permissions, env, migration from hooks)
- `src/cli.rs`, `templates/FTK.md`, `CLAUDE.md`, `docs/FILTERS.md`: documentation updates
- `hooks/ftk-rewrite.sh`: added legacy notice (kept for reference)

**RTK coexistence**: FTK uses PATH shims (no hooks), RTK keeps its own hook entry independently. Zero coupling.

**Omnia review feedback integrated**: trailing slash in regex fixed (`/\.ftk/shims/?$`), preventing potential infinite recursion.

316 tests pass (20 unit tests in init.rs rewritten, 5 integration tests updated/added).

**Key files modified**:
- `shims/flutter` (NEW), `shims/dart` (NEW)
- `src/runner.rs`, `src/init.rs` (major rewrite)
- `tests/integration/main.rs`
- `src/cli.rs`, `templates/FTK.md`, `CLAUDE.md`, `docs/FILTERS.md`, `hooks/ftk-rewrite.sh`

### Hardening: shims and installation robustness ✅

**Completed**: 2026-02-21

Post-5.3 hardening pass to make shims and installation bulletproof.

**Shim improvements** (`shims/flutter`, `shims/dart`):
- Replaced `tr | grep | paste` pipeline with pure POSIX IFS-based loop (zero subprocesses)
- Exact directory match via `case` glob (not substring grep — won't match `.ftk/shims_backup`)
- Extracted `_ftk_clean_path()` function (eliminates code duplication)
- Added `command -v ftk` fallback: passes through to real binary with stderr warning if ftk is uninstalled
- Empty PATH guard: `PATH="${_ftk_new:-/dev/null/nonexistent}"` prevents shell defaulting to "." (current directory)

**Installation improvements** (`src/init.rs`):
- Fixed 3 `.expect()` panics → `.context()` + `?` (no panic on malformed settings.json)
- Atomic shim writes: temp file → chmod → rename (prevents non-executable shims on crash)

**Documentation** (`README.md`):
- Added Troubleshooting section with diagnostic commands and common issues table

**Tests**:
- 2 new unit tests: `test_shim_content_uses_ifs_path_manipulation`, `test_shim_content_has_ftk_fallback`
- Integration test assertions for shim content (IFS, guards, ftk fallback)
- 318 tests pass, clippy clean

**Key files modified**:
- `shims/flutter`, `shims/dart` (rewritten)
- `src/init.rs` (panic-free errors, atomic writes, +2 tests)
- `README.md` (Troubleshooting section)
- `tests/integration/main.rs` (shim content assertions)

### Next Steps

- **Step 5.4**: `cargo install ftk` (publish to crates.io)
- **Step 5.5**: Install script (curl one-liner)
- **Step 5.6**: Version bump to 0.1.0, tag and publish
