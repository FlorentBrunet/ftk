# FTK — Claude Code Hook Protocol Reference

> **LEGACY**: FTK no longer uses Claude Code hooks. Since v0.1, FTK uses **PATH shims** (`~/.ftk/shims/`) for command interception, avoiding a [Claude Code bug](https://github.com/anthropics/claude-code/issues/15897) that prevents multiple hooks from coexisting. See [ARCHITECTURE.md](ARCHITECTURE.md) for the current design.
>
> This document is kept for historical reference only.

## Overview

FTK originally used the Claude Code **PreToolUse** hook to transparently rewrite flutter/dart commands. This document describes the JSON protocol between Claude Code and the hook script.

## Hook Registration

In `~/.claude/settings.json`:

```json
{
  "hooks": {
    "PreToolUse": [
      {
        "matcher": "Bash",
        "hooks": [
          {
            "type": "command",
            "command": "~/.claude/hooks/ftk-rewrite.sh"
          }
        ]
      }
    ]
  }
}
```

- `matcher`: regex matched against tool name (here "Bash" for shell commands)
- `type`: "command" means execute a shell script
- `command`: path to the hook script

## Input (stdin)

Claude Code sends JSON on stdin when the hook fires:

```json
{
  "session_id": "abc123",
  "transcript_path": "/Users/.../.claude/projects/.../transcript.jsonl",
  "cwd": "/Users/.../my_flutter_project",
  "permission_mode": "default",
  "hook_event_name": "PreToolUse",
  "tool_name": "Bash",
  "tool_use_id": "toolu_01...",
  "tool_input": {
    "command": "flutter test --coverage",
    "description": "Run tests with coverage",
    "timeout": 120000
  }
}
```

Key fields:
- `tool_input.command` — the shell command Claude wants to execute
- `tool_name` — always "Bash" for our matcher
- `cwd` — current working directory

## Output (stdout)

To **rewrite** a command, output JSON:

```json
{
  "hookSpecificOutput": {
    "hookEventName": "PreToolUse",
    "permissionDecision": "allow",
    "permissionDecisionReason": "FTK auto-rewrite",
    "updatedInput": {
      "command": "ftk flutter test --coverage",
      "description": "Run tests with coverage",
      "timeout": 120000
    }
  }
}
```

- `permissionDecision`: "allow" (execute), "deny" (block), or "ask" (prompt user)
- `updatedInput`: modified tool_input with rewritten command
- `permissionDecisionReason`: shown in debug logs

To **pass through** without changes: output nothing and exit 0.

## Exit Codes

| Code | Meaning |
|------|---------|
| 0 | Allow — process JSON output if any |
| 2 | Block — stderr becomes Claude's error message |
| Other | Allow — stderr logged in debug mode only |

## Coexistence with RTK

Both hooks are registered as separate entries in the PreToolUse array. Claude Code runs all matching hooks. Since FTK and RTK match non-overlapping command sets, only one will produce a rewrite for any given command.

```json
{
  "hooks": {
    "PreToolUse": [
      {
        "matcher": "Bash",
        "hooks": [{ "type": "command", "command": "~/.claude/hooks/rtk-rewrite.sh" }]
      },
      {
        "matcher": "Bash",
        "hooks": [{ "type": "command", "command": "~/.claude/hooks/ftk-rewrite.sh" }]
      }
    ]
  }
}
```
