# FTK — Flutter Token Killer

CLI proxy that reduces LLM token consumption by 60-90% for Flutter and Dart development commands.

FTK intercepts flutter/dart CLI commands, executes them, and returns compressed output — keeping only errors, summaries, and actionable information. The result: your AI assistant spends tokens on reasoning, not on parsing verbose build logs.

## How It Works

FTK integrates with Claude Code via a [PreToolUse hook](https://code.claude.com/docs/en/hooks). When Claude runs `flutter test`, the hook transparently rewrites it to `ftk flutter test`. FTK executes the real command, compresses the output, and returns the result. Claude never sees the rewrite — it just gets better, shorter output.

```
Claude: "flutter test"  →  hook rewrites  →  "ftk flutter test"
                                                     │
                                              runs flutter test
                                              captures output
                                              compresses 60-90%
                                                     │
Claude sees: "flutter test: OK (42 passed, 0 failed, 3.2s)"
```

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
# Install the Claude Code hook globally
ftk init --global
```

This installs `~/.claude/hooks/ftk-rewrite.sh` and registers it in `~/.claude/settings.json`.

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

Both hooks coexist without conflict. If you use RTK, FTK adds Flutter/Dart coverage that RTK doesn't have. If you don't use RTK, FTK works standalone for Flutter/Dart commands.

## Development

```bash
cargo build            # Build
cargo test             # Run tests
cargo clippy           # Lint
cargo fmt              # Format
cargo insta review     # Review snapshot test changes
```

## Acknowledgments

FTK would not exist without **[RTK](https://github.com/rtk-ai/rtk)**. The architecture, the hook-based approach, the filter pipeline, and the analytics system are all directly inspired by RTK's design. Huge thanks to the RTK team for open-sourcing their work and proving that token-optimized CLI proxies are a game-changer for LLM-assisted development.

## License

MIT
