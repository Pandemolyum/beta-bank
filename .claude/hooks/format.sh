#!/usr/bin/env bash
# PostToolUse hook: format the file Claude just edited.
# Silently does nothing if the formatter isn't installed yet.
set -u
file=$(jq -r '.tool_input.file_path // empty')
[ -z "$file" ] || [ ! -f "$file" ] && exit 0

case "$file" in
  *.rs)
    command -v rustfmt >/dev/null && rustfmt --edition 2021 "$file" 2>/dev/null
    ;;
  */app/*.ts|*/app/*.html|*/app/*.scss|*/app/*.css|*/app/*.json)
    appdir="$CLAUDE_PROJECT_DIR/app"
    [ -x "$appdir/node_modules/.bin/prettier" ] && \
      (cd "$appdir" && ./node_modules/.bin/prettier --write --log-level warn "$file")
    ;;
esac
exit 0
