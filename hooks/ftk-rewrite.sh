#!/bin/bash
# LEGACY: This hook is no longer installed by default.
# FTK now uses PATH shims (~/.ftk/shims/) instead.
# Kept for reference and backward compatibility.
# Run `ftk init --global` to migrate to PATH shims.
#
# Original purpose: Claude Code PreToolUse:Bash hook that rewrites
# flutter/dart commands to their ftk equivalents.

# Guards: skip if ftk not installed or jq missing
if ! command -v ftk &>/dev/null || ! command -v jq &>/dev/null; then
  exit 0
fi

set -euo pipefail

INPUT=$(cat)
CMD=$(echo "$INPUT" | jq -r '.tool_input.command // empty')

if [ -z "$CMD" ]; then
  exit 0
fi

# Skip if already using ftk
case "$CMD" in
  ftk\ *|*/ftk\ *) exit 0 ;;
esac

# Skip heredocs (too complex to rewrite safely)
case "$CMD" in
  *'<<'*) exit 0 ;;
esac

# Skip interactive subcommands (incompatible with piped stdin/stdout)
case "$CMD" in
  *'doctor'*'--android-licenses'*) exit 0 ;;
  *'doctor'*'--machine'*) exit 0 ;;
esac

# Strip leading "cd <path> &&" prefix for matching (monorepo pattern).
# Claude Code uses "cd /project && flutter test" when the working dir differs.
CD_PREFIX=""
MATCH_CMD="$CMD"
if echo "$MATCH_CMD" | grep -qE '^cd[[:space:]]'; then
  CD_PREFIX=$(echo "$MATCH_CMD" | grep -oE '^cd[[:space:]]+[^&]+&&[[:space:]]*' || echo "")
  if [ -n "$CD_PREFIX" ]; then
    MATCH_CMD="${MATCH_CMD:${#CD_PREFIX}}"
  fi
fi

# Strip leading env var assignments for matching
ENV_PREFIX=""
if echo "$MATCH_CMD" | grep -qE '^[A-Za-z_][A-Za-z0-9_]*='; then
  ENV_PREFIX=$(echo "$MATCH_CMD" | grep -oE '^([A-Za-z_][A-Za-z0-9_]*=[^ ]* +)+' || echo "")
  if [ -n "$ENV_PREFIX" ]; then
    MATCH_CMD="${MATCH_CMD:${#ENV_PREFIX}}"
  fi
fi

REWRITTEN=""

# Specific patterns first (more specific before general to avoid shadowing)

# --- build_runner via dart run ---
if echo "$MATCH_CMD" | grep -qE '^dart[[:space:]]+run[[:space:]]+build_runner([[:space:]]|$)'; then
  REWRITTEN="${CD_PREFIX}${ENV_PREFIX}ftk ${MATCH_CMD}"

# --- build_runner via dart pub run ---
elif echo "$MATCH_CMD" | grep -qE '^dart[[:space:]]+pub[[:space:]]+run[[:space:]]+build_runner([[:space:]]|$)'; then
  REWRITTEN="${CD_PREFIX}${ENV_PREFIX}ftk ${MATCH_CMD}"

# --- build_runner via flutter pub run ---
elif echo "$MATCH_CMD" | grep -qE '^flutter[[:space:]]+pub[[:space:]]+run[[:space:]]+build_runner([[:space:]]|$)'; then
  REWRITTEN="${CD_PREFIX}${ENV_PREFIX}ftk ${MATCH_CMD}"

# --- Flutter commands ---
elif echo "$MATCH_CMD" | grep -qE '^flutter[[:space:]]+(build|test|analyze|doctor|pub)([[:space:]]|$)'; then
  REWRITTEN="${CD_PREFIX}${ENV_PREFIX}ftk ${MATCH_CMD}"

# --- Dart commands ---
elif echo "$MATCH_CMD" | grep -qE '^dart[[:space:]]+(analyze|test|pub)([[:space:]]|$)'; then
  REWRITTEN="${CD_PREFIX}${ENV_PREFIX}ftk ${MATCH_CMD}"
fi

# If no FTK match, chain to RTK hook (if installed).
# Claude Code applies updatedInput from the first hook entry only,
# so FTK must be the single entry and delegate non-Flutter commands to RTK.
if [ -z "$REWRITTEN" ]; then
  RTK_HOOK="${HOME}/.claude/hooks/rtk-rewrite.sh"
  if [ -x "$RTK_HOOK" ]; then
    echo "$INPUT" | "$RTK_HOOK"
    exit $?
  fi
  exit 0
fi

# Build updatedInput preserving all original fields
ORIGINAL_INPUT=$(echo "$INPUT" | jq -c '.tool_input')
UPDATED_INPUT=$(echo "$ORIGINAL_INPUT" | jq --arg cmd "$REWRITTEN" '.command = $cmd')

jq -n \
  --argjson updated "$UPDATED_INPUT" \
  '{
    "hookSpecificOutput": {
      "hookEventName": "PreToolUse",
      "permissionDecision": "allow",
      "permissionDecisionReason": "FTK auto-rewrite",
      "updatedInput": $updated
    }
  }'
