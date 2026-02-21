# FTK — Architecture Decision Records

## ADR-001: Rust as implementation language

**Status**: Accepted

**Context**: FTK is a CLI proxy that must start fast, produce a single binary with no runtime dependencies, and handle text processing efficiently.

**Decision**: Use Rust, same as RTK.

**Rationale**:
- Single static binary — no runtime, no dependencies to install
- Sub-millisecond startup — critical since it runs on every flutter/dart command
- Excellent text processing performance (regex, string manipulation)
- Familiar ecosystem for contributors who know RTK
- `rusqlite` with `bundled` feature embeds SQLite directly

**Alternatives considered**:
- Dart (native to Flutter ecosystem, but `dart compile exe` produces larger binaries and slower startup)
- Go (good for CLIs, but less control over binary size and no `LazyLock` equivalent)

---

## ADR-002: Complementary to RTK (not standalone)

**Status**: Accepted

**Context**: The author already uses RTK for git, gh, docker, and other tools. FTK could either replace RTK for Flutter projects or coexist alongside it.

**Decision**: FTK only handles flutter, dart, and build_runner commands. RTK continues handling everything else.

**Rationale**:
- No need to reimplement RTK's 30+ command filters
- Clean separation of concerns — each tool is expert in its domain
- Both tools coexist without conflict (non-overlapping command patterns)
- Simpler codebase, faster to ship

---

## ADR-003: Single crate (no workspace)

**Status**: Accepted

**Context**: Rust projects can use a Cargo workspace to split into multiple crates. FTK is focused on a single binary.

**Decision**: Single crate with modules, no workspace.

**Rationale**:
- Project scope is well-defined and bounded
- Module system provides sufficient organization
- Workspace overhead (separate Cargo.toml per crate, inter-crate dependencies) is unnecessary
- Can migrate to workspace later if needed (e.g., adding a library crate for shared logic)

---

## ADR-004: SQLite bundled for metrics

**Status**: Accepted

**Context**: Token savings metrics need persistent storage. Options: JSON file, SQLite, CSV.

**Decision**: Use `rusqlite` with the `bundled` feature (statically links SQLite into the binary).

**Rationale**:
- Zero external dependencies — works on any platform without SQLite installed
- SQL queries are natural for analytics (SUM, GROUP BY, date ranges)
- Consistent with RTK's approach (shared developer experience)
- Small binary size impact (~1MB)

---

## ADR-005: PATH shims for command interception (replaces hooks)

**Status**: Accepted (revised)

**Context**: FTK initially used Claude Code PreToolUse hooks (like RTK). However, a [Claude Code bug](https://github.com/anthropics/claude-code/issues/15897) prevents multiple PreToolUse entries with `updatedInput` from coexisting — the last hook silently overwrites all others' results. This made FTK and RTK mutually incompatible via hooks.

**Decision**: FTK uses PATH shims (`~/.ftk/shims/flutter`, `~/.ftk/shims/dart`) placed before the real binaries in PATH. RTK continues using its own hook independently.

**Rationale**:
- Sidesteps the Claude Code multi-hook bug entirely
- Zero coupling with RTK — each tool uses its own interception mechanism
- Battle-tested pattern (rbenv, pyenv, nvm all use PATH shims)
- Works with any tool that runs shell commands, not just Claude Code
- Two-variable guard system (`FTK_ENABLED` for session gating, `_FTK_ACTIVE` for recursion prevention) is simple and robust

---

## ADR-006: Token counting by character count

**Status**: Accepted

**Context**: Need to measure token savings for analytics. Accurate tokenization requires a tokenizer library.

**Decision**: Use byte length as token proxy (same as RTK).

**Rationale**:
- Consistent with RTK's metrics (comparable numbers)
- No tokenizer dependency (avoids binary bloat)
- Savings percentages are the same regardless of tokenization method (ratio is preserved)
- Fast — O(1) via `str::len()`

---

## ADR-007: Cross-platform from day one

**Status**: Accepted

**Context**: Flutter development happens on macOS, Linux, and Windows. FTK could start macOS-only and add platforms later.

**Decision**: Support all three platforms from the start.

**Rationale**:
- Rust cross-compilation is straightforward (`cross` or `cargo-zigbuild`)
- Platform-specific code is minimal (only `dirs` crate for data/config paths)
- CI can test all platforms via GitHub Actions matrix
- Avoids platform-specific assumptions early in the codebase
