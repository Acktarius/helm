#!/usr/bin/env bash
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/../../../.." && pwd)"
F="$ROOT/docs/user-guide.md"
fail() { echo "assert-user-guide: $*" >&2; exit 1; }
[[ -f "$F" ]] || fail "missing $F"
# Required section headings / topics (case-insensitive)
for pat in \
  'Install / open' \
  'Navigation' \
  'File operations' \
  'Archives' \
  'Find, view' \
  'Connections' \
  'Settings and keymap' \
  'keymap list'
do
  grep -qiE "$pat" "$F" || fail "missing expected content: $pat"
done
echo USER_GUIDE_OK
