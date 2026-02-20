# FTK - Flutter Token Killer

**Usage**: Token-optimized CLI proxy (60-90% savings on Flutter/Dart commands)

## Meta Commands (always use ftk directly)

```bash
ftk gain              # Show token savings analytics
ftk gain --history    # Show command usage history with savings
ftk discover          # Analyze Claude Code history for missed opportunities
ftk proxy <cmd>       # Execute raw command without filtering (for debugging)
```

## Installation Verification

```bash
ftk --version         # Should show: ftk X.Y.Z
ftk gain              # Should work (not "command not found")
which ftk             # Verify correct binary
```

⚠️ **Name collision**: If `ftk gain` fails, you may have AccessData's Forensic Toolkit (FTK) installed instead.

## Hook-Based Usage

All Flutter/Dart commands are automatically rewritten by the Claude Code hook.
Example: `flutter test` → `ftk flutter test` (transparent, 0 tokens overhead)

Supported: `flutter build|test|analyze|doctor|pub`, `dart analyze|test|pub`, `build_runner` variants.

Refer to CLAUDE.md for full command reference.
