#!/usr/bin/env bash
# Product loop: temp-tree name find + content find + workspace jump.
# Offline (local disk only). Asserts domain hit paths / pane navigation,
# not mere exit 0.
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../../../.." && pwd)"
cd "$REPO_ROOT"

cargo build -p helm-cli
TARGET_DIR="${CARGO_TARGET_DIR:-${REPO_ROOT}/target}"
CLI="${TARGET_DIR}/debug/helm-cli"
test -x "$CLI"

WORKDIR="${REPO_ROOT}/target/e2e-find-files"
rm -rf "$WORKDIR"
mkdir -p "$WORKDIR/nest" "$WORKDIR/docs" "$WORKDIR/same"

printf 'name-only\n' >"$WORKDIR/nest/target.txt"
printf 'nope\n' >"$WORKDIR/nest/other.txt"
printf 'hello FIND_NEEDLE world\n' >"$WORKDIR/docs/match.txt"
printf 'no needle here\n' >"$WORKDIR/docs/miss.txt"
printf 'a\n' >"$WORKDIR/same/hit-a.txt"
printf 'b\n' >"$WORKDIR/same/hit-b.txt"
printf 'x\n' >"$WORKDIR/same/other.md"

# --- one-shot name find ---
NAME_OUT="${WORKDIR}/name.out"
"$CLI" find --root "$WORKDIR" --name target.txt >"$NAME_OUT"
rg -q 'nest/target\.txt' "$NAME_OUT"
if rg -q 'other\.txt' "$NAME_OUT"; then
  echo "name find must not list nest/other.txt:" >&2
  cat "$NAME_OUT" >&2
  exit 1
fi

# --- one-shot content find ---
CONTENT_OUT="${WORKDIR}/content.out"
"$CLI" find --root "$WORKDIR" --name '' --content FIND_NEEDLE >"$CONTENT_OUT"
rg -q 'docs/match\.txt' "$CONTENT_OUT"
if rg -q 'miss\.txt' "$CONTENT_OUT"; then
  echo "content find must not list docs/miss.txt:" >&2
  cat "$CONTENT_OUT" >&2
  exit 1
fi

# --- workspace: find.start → query find → find.jump → path/cursor ---
SCRIPT_JUMP="${WORKDIR}/ws-jump.txt"
{
  echo 'exec find.start {"name":"target.txt"}'
  echo 'query find'
  echo 'exec find.jump {"index":0}'
  echo 'query path left'
  echo 'query cursor left'
} >"$SCRIPT_JUMP"
JUMP_OUT="${WORKDIR}/ws-jump.out"
"$CLI" workspace --root "$WORKDIR" <"$SCRIPT_JUMP" >"$JUMP_OUT" 2>&1 || {
  echo "workspace find.jump failed:" >&2
  cat "$JUMP_OUT" >&2
  exit 1
}
rg -q 'nest/target\.txt' "$JUMP_OUT"
rg -q 'path:.*nest' "$JUMP_OUT"
rg -q 'cursor: target\.txt' "$JUMP_OUT"

# --- workspace: feed-to-listbox selects same-directory hits ---
SCRIPT_FEED="${WORKDIR}/ws-feed.txt"
{
  echo 'exec find.start {"name":"hit"}'
  echo 'query find'
  echo 'exec find.feed_to_listbox'
  echo 'query selection left'
} >"$SCRIPT_FEED"
FEED_OUT="${WORKDIR}/ws-feed.out"
"$CLI" workspace --root "$WORKDIR/same" <"$SCRIPT_FEED" >"$FEED_OUT" 2>&1 || {
  echo "workspace find.feed_to_listbox failed:" >&2
  cat "$FEED_OUT" >&2
  exit 1
}
rg -q 'hit-a\.txt' "$FEED_OUT"
rg -q 'hit-b\.txt' "$FEED_OUT"
rg -q 'selection:.*hit-a\.txt' "$FEED_OUT"
rg -q 'selection:.*hit-b\.txt' "$FEED_OUT"
if rg -q 'selection:.*other\.md' "$FEED_OUT"; then
  echo "feed must not select other.md:" >&2
  cat "$FEED_OUT" >&2
  exit 1
fi

echo FIND_FILES_E2E_OK
