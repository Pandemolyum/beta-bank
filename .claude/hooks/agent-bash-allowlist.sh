#!/usr/bin/env bash
# PreToolUse hook for subagents: allow a Bash command only if it starts with one
# of the prefixes passed as arguments. Exit 2 blocks the call and shows stderr
# to the agent.
#
# Usage (in an agent's frontmatter):
#   command: "\"$CLAUDE_PROJECT_DIR\"/.claude/hooks/agent-bash-allowlist.sh 'git diff' 'git log'"
set -u

cmd=$(jq -r '.tool_input.command // empty')

# Decide whether $1 (the full command) is allowed, given the allowed prefixes
# in the remaining arguments. Return 0 to allow, 1 to block.
is_allowed() {
  local command="$1"; shift
  [ -n "$command" ] || return 1

  # Reject anything that chains, substitutes or redirects: otherwise
  # "git diff; rm -rf x" or "git diff > f" would pass the prefix check.
  case "$command" in
    *[\;\&\|\`\<\>]* | *'$('* | *$'\n'* | *$'\r'*) return 1 ;;
  esac
  # git diff/log can write files via --output.
  case "$command" in
    *--output*) return 1 ;;
  esac

  # The prefix must be the whole command or be followed by a space,
  # so "git diff" doesn't also allow "git difftool".
  local prefix
  for prefix in "$@"; do
    if [ "$command" = "$prefix" ] || [[ "$command" == "$prefix "* ]]; then
      return 0
    fi
  done
  return 1
}

if is_allowed "$cmd" "$@"; then
  exit 0
fi

echo "Blocked by agent allowlist: '$cmd'. Allowed command prefixes: $*" >&2
exit 2
