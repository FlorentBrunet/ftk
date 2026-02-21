# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Language

The user writes prompts in French or Franglais. Always respond in French. However, all code, comments, documentation, commit messages, and technical artifacts must be written in US English.

## User Profile

The user is an experienced developer (Java/C background, computer science and computer vision research). He is new to Rust. Explain Rust-specific concepts (ownership, lifetimes, borrowing) when introducing them. Draw parallels with Java/C when helpful.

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
bash -n shims/flutter         # Validate shim script syntax
```

## Architecture

- **Shim system**: `shims/flutter` and `shims/dart` are PATH shims installed to `~/.ftk/shims/`. They intercept `flutter`/`dart` commands and route them through FTK for output compression. Controlled by `FTK_ENABLED` env var (set in Claude Code `settings.json`). Recursion prevented by `_FTK_ACTIVE` env var (set by `runner.rs`).
- **Filter pipeline**: `src/filters/mod.rs` defines the `CommandFilter` trait. Each filter matches a command pattern and compresses its output. `FilterRegistry` holds all filters; first match wins.
- **Execution flow**: `main.rs` dispatches by first arg (`flutter`/`dart` → `run_filtered`, meta commands → dedicated modules). `runner.rs` spawns the real command and captures output. The matching filter compresses it. `tracking.rs` records metrics in SQLite.
- **Passthrough fallback**: The shims route *all* `flutter`/`dart` commands through FTK. If no filter matches the subcommand (e.g. `flutter create`), `run_filtered` returns the raw output unchanged via `FilterResult::passthrough`. This ensures unsupported subcommands work transparently.
- **Adding a filter**: see `docs/FILTERS.md` for the step-by-step guide.

## Key Files

- `src/filters/mod.rs` — `CommandFilter` trait, `FilterResult`, `FilterRegistry`
- `src/filters/common.rs` — shared utilities (strip_ansi, dedup, etc.)
- `src/runner.rs` — command execution engine (sets `_FTK_ACTIVE=1` on child processes)
- `src/tracking.rs` — SQLite metrics storage
- `shims/flutter`, `shims/dart` — PATH shims for command interception
- `hooks/ftk-rewrite.sh` — legacy Claude Code hook (kept for reference)

## Conventions

- Filters are in `src/filters/<command_name>.rs`, one per command
- Fixture files for testing go in `fixtures/`
- Snapshot tests use `insta` crate
- Release profile uses LTO + strip for small binaries
- `#![allow(dead_code)]` at crate root during development (remove before v0.1 release)

## Rust Coding Standards

### Error Handling
- FTK is a single binary: use `anyhow` with `.context()` / `.with_context()` throughout.
- Never use `.unwrap()` or `.expect()` outside of tests. Use `?` operator.

### Ownership and Borrowing
- Prefer borrowing (`&T`, `&mut T`) over cloning. Clone only when ownership transfer is required.
- Use `&str` in function parameters, `String` for owned data in structs.
- When in doubt, start with borrowing; the compiler will tell you if you need ownership.

### Idiomatic Patterns
- Use `match` and `if let` instead of chains of `if` / `else if` with type checks.
- Use iterators (`.iter()`, `.map()`, `.filter()`, `.collect()`) instead of indexed loops.
- Use `Option` and `Result` consistently. Never use sentinel values.
- Naming: `snake_case` for functions/variables, `CamelCase` for types/traits, `SCREAMING_SNAKE_CASE` for constants.

### Safety
- No `unsafe` unless justified with a `// SAFETY:` comment explaining the invariants.
- No `.unwrap()` in non-test code (use `?` or return `Result`).

## Testing Strategy

- **Unit tests**: inline `#[cfg(test)] mod tests` in each source file. Test all public APIs.
- **Fixture-based tests**: capture real Flutter/Dart command output in `fixtures/`, use as test inputs.
- **Snapshot tests**: `insta` crate for validating exact filter compression output.
- **Integration tests**: in `tests/integration/` for end-to-end CLI invocations.
- Run `cargo test` before every commit.

### Test Coverage Expectations

Every filter must be tested across multiple dimensions:

- **Happy paths**: successful command output with various content patterns.
- **Error cases**: command failures, non-zero exit codes, malformed output.
- **Edge cases**: empty output, output with only ANSI codes, very long output, output with no compressible content.
- **Compression quality**: verify that compressed output preserves essential information while achieving meaningful token savings.

### Test Failure Diagnosis

**When a test fails**, always verify whether the test itself is wrong or the tested code has a problem. Don't blindly fix the test to make it pass — the failure might reveal a real bug in the implementation. Investigate root causes before changing either side.

## Development Workflow

Development follows the phased roadmap in `docs/ROADMAP.md`. Each phase is broken into numbered steps. Each step is a self-contained unit with:
- Clear scope and deliverables
- Tests as acceptance criteria
- A commit at the end

**The user decides** when to move to the next step. Always present what was accomplished and propose next steps. Ask questions when requirements are ambiguous.

## Progress Tracking

Current progress is tracked in `docs/PROGRESS.md`. **Update it at the end of every work session** with:
- What was completed
- What's in progress
- Next steps
- Key files modified

## Quality Gates

### Research Phase

Before implementing any non-trivial step, perform **web research** (`WebSearch`) to find the best approach: optimal algorithms, recommended Rust crates, known pitfalls. Summarize findings and incorporate them into the plan.

### Plan Review

Before implementing any step, submit the plan to **Omnia** (`mcp__omnia__review_plan`) for independent review. Provide full context: user requirements, target files, objectives, design choices, and constraints. Integrate pertinent feedback before starting implementation.

### Code Review

After completing any implementation step, perform a code review:
1. **Self-review**: read all changed code, check for bugs, style issues, missing tests.
2. **Omnia review**: submit the code to `mcp__omnia__review_code` with relevant context (what was implemented, design decisions, files changed). Integrate pertinent comments before committing.

Always provide good context to Omnia: user requirements, modified files, objectives, and key design choices.

### Handling Omnia Disagreements

When Omnia's feedback diverges from your own assessment, **do not silently resolve the disagreement**. Instead:
1. Clearly present the differences to the user (your position vs. Omnia's position).
2. Ask the user what they want to do before integrating or dismissing the feedback.

## Post-Implementation Recap

After completing any implementation step, always:
1. **Update `docs/PROGRESS.md`** with current status.
2. **Present a recap to the user** summarizing what was accomplished, decisions made, and proposed next steps.

## Context Recovery

At the start of a new session, if context is unclear:
1. Read `docs/PROGRESS.md` for current state
2. Read `CLAUDE.md` (this file) for standards
3. Check recent git log: `git log --oneline -10`
4. Read the relevant section of `docs/ROADMAP.md` for current phase details
