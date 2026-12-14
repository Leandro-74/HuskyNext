#!/bin/sh
# Antigravity hook: reads the hook JSON payload from stdin.
# Run with the "attention" argument from PreToolUse (ask_question), or with
# no argument from Stop, where it maps the termination reason to an alert.
input=$(cat)

notify() {
  huskynext --notify "$1" --from antigravity >/dev/null 2>&1 || true
}

if [ "${1:-}" = "attention" ]; then
  notify attention
  printf '{}\n'
  exit 0
fi

if printf '%s' "$input" | grep -Eq '"terminationReason"[[:space:]]*:[[:space:]]*"ERROR"'; then
  notify error
elif printf '%s' "$input" | grep -Eq '"fullyIdle"[[:space:]]*:[[:space:]]*true'; then
  notify complete
fi

printf '{"decision":"stop"}\n'
