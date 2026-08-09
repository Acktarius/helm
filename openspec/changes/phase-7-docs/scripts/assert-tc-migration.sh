#!/usr/bin/env bash
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/../../../.." && pwd)"
F="$ROOT/docs/tc-migration.md"
fail() { echo "assert-tc-migration: $*" >&2; exit 1; }
[[ -f "$F" ]] || fail "missing $F"
grep -qiE 'hands already know|already know Helm' "$F" || fail "missing 'hands already know' framing"
grep -qiE 'Cheat sheet|Chord cheat' "$F" || fail "missing cheat sheet section"
for key in 'F3' 'F4' 'F5' 'F6' 'F7' 'F8' 'Ctrl+F' 'Ctrl+P'; do
  grep -qF "$key" "$F" || fail "missing chord: $key"
done
grep -qiE 'deviation|§7\.2|7\.2' "$F" || fail "missing §7.2 deviation callouts"
echo TC_MIGRATION_OK
