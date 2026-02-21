# FTK — Project Brief

## Vision

FTK (Flutter Token Killer) is a CLI proxy that reduces LLM token consumption by 60-90% for Flutter and Dart development commands. It makes AI coding assistants more effective by giving them compressed, signal-rich output instead of raw verbose logs.

## Problem

Flutter/Dart tooling produces extremely verbose output:
- `build_runner` logs every file it processes (80-90% noise)
- `flutter build` dumps full Gradle/Xcode build logs (70-80% noise)
- `flutter test` shows loading progress and redundant paths (40-60% noise)
- `flutter doctor` includes version details and paths for passing checks (50-70% noise)

When an AI assistant (Claude Code, Cursor, etc.) runs these commands, the raw output fills the context window with noise, reducing the assistant's ability to reason about the actual results.

## Solution

FTK intercepts Flutter/Dart CLI commands via PATH shims (`~/.ftk/shims/`), executes them, and returns compressed output. The compression is transparent — the AI assistant sees only relevant information (errors, summaries, actionable items) while noise is stripped.

## Target Users

- Developers using AI coding assistants with Flutter/Dart projects
- Primary: Claude Code users
- Secondary: Cursor, Windsurf, Gemini CLI, Aider users

## Relationship with RTK

FTK is **complementary** to RTK (Rust Token Killer):
- RTK handles: git, gh, cargo, docker, kubectl, npm, pnpm, pytest, and 30+ other tools
- FTK handles: flutter, dart, and build_runner **only**
- Both tools coexist without conflict — FTK uses PATH shims, RTK uses its own hook
- Zero coupling between the two tools

## Scope — MVP (v0.1)

Commands covered in the first release:

| Command | Expected Savings |
|---------|-----------------|
| `flutter build` (apk, ios, web) | 70-80% |
| `flutter test` | 40-60% |
| `flutter analyze` | 40-60% |
| `flutter doctor` | 50-70% |
| `flutter pub get/upgrade` | 30-50% |
| `dart analyze` | 40-60% |
| `dart test` | 40-60% |
| `build_runner` (via dart run) | 80-90% |

Meta commands:
- `ftk init` — install PATH shims and configure Claude Code settings
- `ftk gain` — display token savings analytics
- `ftk discover` — find missed optimization opportunities in session history
- `ftk proxy` — run a command without filtering
- `ftk config` — show/create configuration

## Non-Goals (v0.1)

- Platform-specific build tools (Gradle, Xcode, CocoaPods, ADB) — deferred to v0.2+
- `flutter run` live streaming with filtering — complex, deferred
- Cloud analytics — not planned
- IDE plugin — not planned (PATH shim approach is IDE-agnostic)
