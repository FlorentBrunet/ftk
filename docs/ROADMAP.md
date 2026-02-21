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

- [x] 1.1. Capture real `flutter analyze` output as fixture files
- [x] 1.2. Implement `FlutterAnalyzeFilter` compression logic
- [x] 1.3. Snapshot tests with insta
- [x] 1.4. Implement `ftk init --global` (install hook + patch settings.json)
- [x] 1.5. End-to-end test: `ftk flutter analyze` produces compressed output

**Milestone**: First command produces real token savings.

## Phase 2: Core Filters

Implement the highest-impact filters.

- [x] 2.1. `FlutterTestFilter` — parse summary line, extract failures
- [x] 2.2. `DartTestFilter` — same strategy as flutter test
- [x] 2.3. `FlutterBuildFilter` — strip build logs, keep status + errors
- [x] 2.4. `BuildRunnerFilter` — strip [INFO]/[FINE], keep summary + errors
- [x] 2.5. `DartAnalyzeFilter` — same strategy as flutter analyze
- [x] 2.6. Fixture files for each filter
- [x] 2.7. Update hook script with all patterns

**Milestone**: All HIGH priority commands have working filters.

## Phase 3: Analytics and Polish

- [x] 3.1. `FlutterDoctorFilter` — keep status icons + issues only
- [x] 3.2. `FlutterPubFilter` — summary of changed dependencies
- [x] 3.3. `ftk gain` — full analytics display with per-command breakdown
- [x] 3.4. `ftk config --create` — generate default config file
- [x] 3.5. Colored terminal output for gain display
- [x] 3.6. Token savings tracking verified across all filters

**Milestone**: Full feature set for MVP commands.

## Phase 4: Discovery and Documentation

- [x] 4.1. `ftk discover` — scan Claude Code transcripts for unoptimized flutter/dart commands
- [x] 4.2. `FTK.md` for Claude instructions (minimal, like RTK's approach)
- [x] 4.3. Enhance `ftk init` to create FTK.md reference
- [x] 4.4. Integration tests for all meta commands (init, gain, discover, config)

**Milestone**: Feature parity with RTK's meta-command set.

## Phase 5: Release Engineering

- [x] 5.1. GitHub Actions release workflow (cross-compile for macOS/Linux/Windows)
- [x] 5.2. Homebrew formula
- [x] 5.3. Replace hook-based interception with PATH shims (independent from RTK)
- [ ] 5.4. `cargo install ftk` (publish to crates.io)
- [ ] 5.5. Install script (curl one-liner)
- [ ] 5.6. Version bump to 0.1.0, tag and publish

**Milestone**: v0.1.0 publicly released.

## Phase 6: Advanced Features (Future)

- [ ] 6.1. Platform build tools: Gradle output compression
- [ ] 6.2. Platform build tools: Xcode build output compression
- [ ] 6.3. Platform build tools: CocoaPods (`pod install`) compression
- [ ] 6.4. `adb logcat` filtering (Android runtime logs)
- [ ] 6.5. `flutter run` live output streaming with filtering
- [ ] 6.6. `flutter pub outdated` table compression
- [ ] 6.7. Ultra-compact mode (`-u` flag)
- [ ] 6.8. Per-project scope for tracking
- [ ] 6.9. Unified savings view with RTK
- [ ] 6.10. Graceful degradation when tracking DB fails (log warning instead of propagating error)
