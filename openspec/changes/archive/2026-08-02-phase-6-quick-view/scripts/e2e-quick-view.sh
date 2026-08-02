#!/usr/bin/env bash
# Product loop: quick-view toggle → live cursor sync → toggle off → listings.
# Offline (local disk only). Asserts domain preview / listing content, not mere exit 0.
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../../../../.." && pwd)"
cd "$REPO_ROOT"
test -f Cargo.toml

cargo build -p helm-cli
TARGET_DIR="${CARGO_TARGET_DIR:-${REPO_ROOT}/target}"
CLI="${TARGET_DIR}/debug/helm-cli"
test -x "$CLI"

WORKDIR="${REPO_ROOT}/target/e2e-quick-view"
rm -rf "$WORKDIR"
mkdir -p "$WORKDIR"

MARKER_A='qv-e2e-file-A-body'
MARKER_B='qv-e2e-file-B-body'
printf '%s\n' "$MARKER_A" >"$WORKDIR/a.txt"
printf '%s\n' "$MARKER_B" >"$WORKDIR/b.txt"

# Name-ascending view order → index 0 = a.txt, cursor.down → b.txt.
SCRIPT_WS="${WORKDIR}/ws-quick-view.txt"
{
  echo 'wait'
  echo 'exec cursor.to {"index":0}'
  echo 'exec view.quick_toggle'
  echo 'query quick-view'
  echo 'exec cursor.down'
  echo 'query quick-view'
  echo 'exec view.quick_toggle'
  echo 'query window left'
  echo 'query window right'
} >"$SCRIPT_WS"

WS_OUT="${WORKDIR}/ws-quick-view.out"
"$CLI" workspace --root "$WORKDIR" <"$SCRIPT_WS" >"$WS_OUT" 2>&1 || {
  echo "workspace quick-view product loop failed:" >&2
  cat "$WS_OUT" >&2
  exit 1
}

rg -q "$MARKER_A" "$WS_OUT"
rg -q "$MARKER_B" "$WS_OUT"
rg -q 'a\.txt' "$WS_OUT"
rg -q 'b\.txt' "$WS_OUT"

echo QUICK_VIEW_E2E_OK
