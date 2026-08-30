#!/usr/bin/env bash
# Product loop for networking-visible-discovery. Runs the real desktop twice:
# deterministic discovery/availability/action first, then the saved-SFTP loop
# with its core-owned PaneChrome label check. The final token is printed only
# after both mode-specific lines pass field-level assertions.
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../../../.." && pwd)"
cd "$REPO_ROOT"
test -f Cargo.toml

command -v xdpyinfo >/dev/null 2>&1 && xdpyinfo >/dev/null 2>&1 || {
  echo "no usable X display (DISPLAY=${DISPLAY:-unset}) — this loop drives a real window" >&2
  exit 1
}

# Keep a fast wiring assertion at the front of the expensive release build.
pushd apps/helm-desktop/frontend >/dev/null
test -d node_modules || npm ci
npm exec vitest run src/networking-autorun.source.test.ts
npm run build
popd >/dev/null

cargo build --release -p helm-desktop
DESKTOP="${CARGO_TARGET_DIR:-${REPO_ROOT}/target}/release/helm-desktop"
test -x "$DESKTOP"

cargo build -p helm-cli
CLI="${CARGO_TARGET_DIR:-${REPO_ROOT}/target}/debug/helm-cli"
test -x "$CLI"

mkdir -p "${REPO_ROOT}/target"
WORKDIR="$(mktemp -d "${REPO_ROOT}/target/e2e-networking-visible-discovery.XXXXXX")"
cleanup() {
  case "$WORKDIR" in
    "${REPO_ROOT}/target/e2e-networking-visible-discovery."*) rm -rf -- "$WORKDIR" ;;
    *) echo "refusing to remove unexpected workdir: $WORKDIR" >&2 ;;
  esac
}
trap cleanup EXIT

mkdir -p "$WORKDIR/src" "$WORKDIR/store" "$WORKDIR/queue"
for i in $(seq 1 30); do
  printf 'fixture-%s\n' "$i" >"$WORKDIR/src/entry_${i}.txt"
done

SETTINGS="$WORKDIR/store/settings.toml"
"$CLI" settings --store "$SETTINGS" set ui.first_run_seen true >/dev/null

# The caller owns every path this script creates. Snapshot the legacy standalone
# autorun directory pattern so the connections run must not leave a new sibling
# under the machine temp root.
AUTORUN_TMP_ROOT="${TMPDIR:-/tmp}"
LEAKS_BEFORE="$WORKDIR/connections-autorun-dirs.before"
LEAKS_AFTER="$WORKDIR/connections-autorun-dirs.after"
find "$AUTORUN_TMP_ROOT" -mindepth 1 -maxdepth 1 -type d \
  -name 'helm-connections-autorun-*' -printf '%f\n' | LC_ALL=C sort >"$LEAKS_BEFORE"

run_desktop() {
  local mode="$1"
  local out="$2"
  set +e
  timeout 150 env \
    HELM_SETTINGS_FILE="$SETTINGS" \
    HELM_KEYMAP_FILE="$WORKDIR/store/keymap.toml" \
    HELM_HOTLIST_FILE="$WORKDIR/store/hotlist.toml" \
    HELM_SESSION_FILE="$WORKDIR/store/session-${mode}.toml" \
    HELM_CONNECTIONS_FILE="$WORKDIR/store/connections-${mode}.toml" \
    HELM_QUEUE_DIR="$WORKDIR/queue/${mode}" \
    WEBKIT_DISABLE_DMABUF_RENDERER=1 \
    HELM_UI_AUTORUN="$mode" \
    DISPLAY="${DISPLAY:-:0}" \
    "$DESKTOP" "$WORKDIR/src" >"$out" 2>&1
  local code=$?
  set -e
  if [ "$code" -ne 0 ]; then
    echo "$mode autorun must succeed (exit $code):" >&2
    cat "$out" >&2
    exit 1
  fi
}

NETWORKING_OUT="$WORKDIR/networking.out"
run_desktop networking "$NETWORKING_OUT"
networking_line="$(rg -m1 '^NETWORKING_UI_OK ' "$NETWORKING_OUT" || true)"
if [ -z "$networking_line" ]; then
  echo "expected NETWORKING_UI_OK field line:" >&2
  cat "$NETWORKING_OUT" >&2
  exit 1
fi
for field in \
  'discovery_count=2' \
  'smb_correlated=true' \
  'sftp_present=true' \
  'partial_error=true' \
  'reachable=Available' \
  'unavailable=Unavailable' \
  'drive_error=DriveUnavailable' \
  'action_landed=true'; do
  if [[ " $networking_line " != *" $field "* ]]; then
    echo "NETWORKING_UI_OK missing field $field: $networking_line" >&2
    cat "$NETWORKING_OUT" >&2
    exit 1
  fi
done

CONNECTIONS_OUT="$WORKDIR/connections.out"
run_desktop connections "$CONNECTIONS_OUT"
EXPECTED_CONNECTIONS_FILE="$WORKDIR/store/connections-connections.toml"
if [ ! -f "$EXPECTED_CONNECTIONS_FILE" ]; then
  echo "connections autorun ignored caller-owned HELM_CONNECTIONS_FILE: $EXPECTED_CONNECTIONS_FILE" >&2
  cat "$CONNECTIONS_OUT" >&2
  exit 1
fi
helper_leak="$(find "$WORKDIR/store" -mindepth 1 -maxdepth 1 -type d \
  -name '.helm-connections-autorun-*' -print -quit)"
if [ -n "$helper_leak" ]; then
  echo "connections autorun left its TempDir helper behind: $helper_leak" >&2
  cat "$CONNECTIONS_OUT" >&2
  exit 1
fi
find "$AUTORUN_TMP_ROOT" -mindepth 1 -maxdepth 1 -type d \
  -name 'helm-connections-autorun-*' -printf '%f\n' | LC_ALL=C sort >"$LEAKS_AFTER"
if ! cmp -s "$LEAKS_BEFORE" "$LEAKS_AFTER"; then
  echo "connections autorun leaked a directory outside the script workdir:" >&2
  diff -u "$LEAKS_BEFORE" "$LEAKS_AFTER" >&2 || true
  exit 1
fi
connections_line="$(rg -m1 '^CONNECTIONS_UI_OK ' "$CONNECTIONS_OUT" || true)"
if [ -z "$connections_line" ]; then
  echo "expected CONNECTIONS_UI_OK field line:" >&2
  cat "$CONNECTIONS_OUT" >&2
  exit 1
fi
for field in \
  'saved=true' \
  'connected=true' \
  'listing=true' \
  'pane_kind=Sftp' \
  'pane_label=autorun-fixture' \
  'tofu=true' \
  'mismatch_refused=true'; do
  if [[ " $connections_line " != *" $field "* ]]; then
    echo "CONNECTIONS_UI_OK missing field $field: $connections_line" >&2
    cat "$CONNECTIONS_OUT" >&2
    exit 1
  fi
done

echo "NETWORKING_VISIBLE_DISCOVERY_OK $networking_line $connections_line"
