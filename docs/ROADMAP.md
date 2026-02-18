# FTK — Roadmap

## Phase 0: Project Skeleton ✅

Set up the Rust project structure, documentation, and CI.

- [x] Cargo.toml with all dependencies
- [x] Source stubs (all modules compile)
- [x] CommandFilter trait and FilterRegistry
- [x] Hook script template
- [x] CI workflow (GitHub Actions)
- [x] Project documentation (BRIEF, ARCHITECTURE, DECISIONS, ROADMAP)
- [x] README.md and CLAUDE.md

## Phase 1: First Working Filter

Implement the first real filter to validate the end-to-end pipeline.

- [ ] Capture real `flutter analyze` output as fixture files
- [ ] Implement `FlutterAnalyzeFilter` compression logic
- [ ] Snapshot tests with insta
- [ ] Implement `ftk init --global` (install hook + patch settings.json)
- [ ] End-to-end test: `ftk flutter analyze` produces compressed output

**Milestone**: First command produces real token savings.

## Phase 2: Core Filters

Implement the highest-impact filters.

- [ ] `FlutterTestFilter` — parse summary line, extract failures
- [ ] `DartTestFilter` — same strategy as flutter test
- [ ] `FlutterBuildFilter` — strip build logs, keep status + errors
- [ ] `BuildRunnerFilter` — strip [INFO]/[FINE], keep summary + errors
- [ ] `DartAnalyzeFilter` — same strategy as flutter analyze
- [ ] Fixture files for each filter
- [ ] Update hook script with all patterns

**Milestone**: All HIGH priority commands have working filters.

## Phase 3: Analytics and Polish

- [ ] `FlutterDoctorFilter` — keep status icons + issues only
- [ ] `FlutterPubFilter` — summary of changed dependencies
- [ ] `ftk gain` — full analytics display with per-command breakdown
- [ ] `ftk config --create` — generate default config file
- [ ] Colored terminal output for gain display
- [ ] Token savings tracking verified across all filters

**Milestone**: Full feature set for MVP commands.

## Phase 4: Discovery and Documentation

- [ ] `ftk discover` — scan Claude Code transcripts for unoptimized flutter/dart commands
- [ ] `FTK.md` for Claude instructions (minimal, like RTK's approach)
- [ ] Enhance `ftk init` to create FTK.md reference
- [ ] Integration tests for all meta commands (init, gain, discover, config)

**Milestone**: Feature parity with RTK's meta-command set.

## Phase 5: Release Engineering

- [ ] GitHub Actions release workflow (cross-compile for macOS/Linux/Windows)
- [ ] Homebrew formula
- [ ] `cargo install ftk` (publish to crates.io)
- [ ] Install script (curl one-liner)
- [ ] Version bump to 0.1.0, tag and publish

**Milestone**: v0.1.0 publicly released.

## Phase 6: Advanced Features (Future)

- [ ] Platform build tools: Gradle output compression
- [ ] Platform build tools: Xcode build output compression
- [ ] Platform build tools: CocoaPods (`pod install`) compression
- [ ] `adb logcat` filtering (Android runtime logs)
- [ ] `flutter run` live output streaming with filtering
- [ ] `flutter pub outdated` table compression
- [ ] Ultra-compact mode (`-u` flag)
- [ ] Per-project scope for tracking
- [ ] Unified savings view with RTK
