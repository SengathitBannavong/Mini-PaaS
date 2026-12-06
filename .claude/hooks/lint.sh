#!/usr/bin/env bash
# PostToolUse hook: format + lint the file Claude just edited.
# Exit 2 shows the warnings to Claude (the edit is already applied, nothing is blocked).
f=$(jq -r '.tool_input.file_path // empty')
root=$(git -C "$(dirname "$0")" rev-parse --show-toplevel)
case "$f" in
  "$root"/minipaas/*.rs)
    rustfmt --edition 2024 "$f"
    out=$(cd "$root/minipaas" && cargo clippy --quiet --message-format=short 2>&1 | grep -F "${f#"$root"/minipaas/}") ;;
  "$root"/minipaas/ui/src/*.ts|"$root"/minipaas/ui/src/*.tsx)
    out=$(cd "$root/minipaas/ui" && npx --no-install oxlint "$f" 2>&1 | grep -E "warning|error") ;;
esac
[ -z "$out" ] && exit 0
echo "$out" >&2
exit 2
