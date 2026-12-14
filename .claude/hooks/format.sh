#!/usr/bin/env bash
# PostToolUse hook: format the file Claude just edited.
# Silently does nothing if the formatter isn't installed yet.
set -u
file=$(jq -r '.tool_input.file_path // empty')
[ -z "$file" ] || [ ! -f "$file" ] && exit 0

case "$file" in
  *.rs)
    # No --edition flag: rustfmt reads it from the repo-root rustfmt.toml,
    # which must match the workspace edition in Cargo.toml.
    # On failure (usually a syntax error), report to Claude via exit 2.
    if command -v rustfmt >/dev/null; then
      if ! out=$(rustfmt "$file" 2>&1); then
        printf 'rustfmt failed on %s:\n%s\n' "$file" "$out" >&2
        exit 2
      fi
    fi
    ;;
  */app/*.ts|*/app/*.html|*/app/*.scss|*/app/*.css|*/app/*.json|*/app/*.js|*/app/*.mjs)
    appdir="$CLAUDE_PROJECT_DIR/app"
    [ -x "$appdir/node_modules/.bin/prettier" ] && \
      (cd "$appdir" && ./node_modules/.bin/prettier --write --log-level warn "$file")
    ;;
esac
exit 0
