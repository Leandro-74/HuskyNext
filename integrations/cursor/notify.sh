#!/bin/sh
# Cursor hook: reads the hook JSON payload from stdin and always answers {}.
cat >/dev/null
huskynext --notify "${1:-complete}" --from cursor >/dev/null 2>&1 || true
printf '{}\n'
