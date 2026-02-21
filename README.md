# FTK — Flutter Token Killer

CLI proxy that reduces LLM token consumption by 60-90% for Flutter and Dart development commands.

FTK intercepts flutter/dart CLI commands, executes them, and returns compressed output — keeping only errors, summaries, and actionable information. The result: your AI assistant spends tokens on reasoning, not on parsing verbose build logs.

## How It Works

FTK uses **PATH shims** — lightweight shell scripts placed before the real `flutter`/`dart` binaries in your PATH. When Claude Code runs `flutter test`, the shim transparently redirects to `ftk flutter test`. FTK executes the real command, compresses the output, and returns the result. Claude never sees the redirect — it just gets better, shorter output.

```
Claude: "flutter test"
  → shell finds ~/.ftk/shims/flutter (first in PATH)
  → shim detects FTK_ENABLED=1 → exec ftk flutter test
  → FTK runs the real flutter, compresses output 60-90%
  → Claude sees: "flutter test: OK (42 passed, 0 failed, 3.2s)"
```

Two environment variables control the shims:

| Variable | Set by | Purpose |
|----------|--------|---------|
| `FTK_ENABLED=1` | Claude Code session (`settings.json` env) | Only activate shims inside Claude Code |
| `_FTK_ACTIVE=1` | FTK internally (on child process) | Prevent infinite recursion |

In a regular terminal (no `FTK_ENABLED`), the shims pass through to the real binaries with zero overhead.

## Supported Commands

| Command | Savings | What's compressed |
|---------|---------|-------------------|
| `flutter build` | 70-80% | Gradle/Xcode build logs, progress lines |
| `flutter test` | 40-60% | Loading lines, paths; keeps failures |
| `flutter analyze` | 40-60% | Preamble; groups issues by severity |
| `flutter doctor` | 50-70% | Paths, versions for passing checks |
| `flutter pub get/upgrade` | 30-50% | Unchanged dependencies |
| `dart analyze` | 40-60% | Same as flutter analyze |
| `dart test` | 40-60% | Same as flutter test |
| `build_runner` | 80-90% | [INFO]/[FINE] lines, per-file progress |

## Installation

### Homebrew (macOS / Linux)

```bash
brew tap FlorentBrunet/ftk
brew install ftk
```

### From source

```bash
cargo install --path .
```

### Setup

```bash
# Install PATH shims and configure Claude Code
ftk init --global
```

This:
1. Installs shim scripts to `~/.ftk/shims/`
2. Adds `FTK_ENABLED=1` to `~/.claude/settings.json` (env section)
3. Adds auto-approval rules for `flutter`/`dart` commands (permissions section)

Then add the shims directory to your PATH (in `~/.zshrc` or `~/.bashrc`):

```bash
export PATH="$HOME/.ftk/shims:$PATH"
```

Restart your shell and Claude Code for changes to take effect.

## Meta Commands

```bash
ftk gain              # Show token savings analytics
ftk gain --history    # Show command usage history
ftk discover          # Find missed optimization opportunities
ftk proxy <cmd>       # Run command without filtering
ftk config            # Show current configuration
ftk config --create   # Create default config file
```

## Relationship with RTK

FTK is **heavily inspired by [RTK](https://github.com/rtk-ai/rtk)** (Rust Token Killer) by the [rtk-ai](https://github.com/rtk-ai) team. RTK pioneered the concept of a token-optimized CLI proxy for LLM-assisted development, and FTK applies the same approach to the Flutter/Dart ecosystem. FTK is an independent project with no affiliation to the RTK authors — just a grateful user who wanted the same experience for Flutter/Dart.

The two tools are **complementary** and designed to coexist:

- **RTK** handles: git, gh, cargo, docker, kubectl, npm, pytest, and 30+ other tools
- **FTK** handles: flutter, dart, and build_runner only

### Why PATH shims instead of hooks?

RTK uses Claude Code's [PreToolUse hook](https://docs.anthropic.com/en/docs/claude-code/hooks) system to intercept commands. FTK initially did the same, but a [Claude Code bug](https://github.com/anthropics/claude-code/issues/15897) prevents multiple PreToolUse hooks with `updatedInput` from coexisting — the last hook silently overwrites all others' results, even when it returns nothing.

Rather than creating fragile workarounds (hook chaining, shared scripts), FTK switched to **PATH shims**: a simpler, battle-tested pattern used by tools like rbenv and pyenv. This guarantees that FTK and RTK work independently with **zero coupling** — each tool uses its own interception mechanism, and neither needs to know the other exists.

## Development

```bash
cargo build            # Build
cargo test             # Run tests
cargo clippy           # Lint
cargo fmt              # Format
cargo insta review     # Review snapshot test changes
```

## Acknowledgments

FTK would not exist without **[RTK](https://github.com/rtk-ai/rtk)**. The architecture, the filter pipeline, and the analytics system are all directly inspired by RTK's design. Huge thanks to the RTK team for open-sourcing their work and proving that token-optimized CLI proxies are a game-changer for LLM-assisted development.

## License

MIT
