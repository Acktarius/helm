#!/usr/bin/env bash
# Real desktop product loop for broader LAN discovery. Socket-free mDNS and
# WS-Discovery child fakes run through the production composite, continuous
# worker, core cache, event/query bridge, and the still-open Locations menu.
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../../../.." && pwd)"
cd "$REPO_ROOT"
test -f Cargo.toml

command -v xdpyinfo >/dev/null 2>&1 && xdpyinfo >/dev/null 2>&1 || {
  echo "no usable X display (DISPLAY=${DISPLAY:-unset}) — this loop drives a real window" >&2
  exit 1
}

# Catch acceptance wiring drift before paying for the release build.
pushd apps/helm-desktop/frontend >/dev/null
test -d node_modules || npm ci
npm exec vitest run src/networking-autorun.test.ts src/networking-autorun.source.test.ts
npm run build
popd >/dev/null

cargo build --release -p helm-desktop
DESKTOP="${CARGO_TARGET_DIR:-${REPO_ROOT}/target}/release/helm-desktop"
test -x "$DESKTOP"

cargo build -p helm-cli
CLI="${CARGO_TARGET_DIR:-${REPO_ROOT}/target}/debug/helm-cli"
test -x "$CLI"

mkdir -p "${REPO_ROOT}/target"
WORKDIR="$(mktemp -d "${REPO_ROOT}/target/e2e-networking-broader-discovery.XXXXXX")"
cleanup() {
  case "$WORKDIR" in
    "${REPO_ROOT}/target/e2e-networking-broader-discovery."*) rm -rf -- "$WORKDIR" ;;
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

NETWORKING_OUT="$WORKDIR/networking.out"
set +e
timeout 180 env \
  HELM_SETTINGS_FILE="$SETTINGS" \
  HELM_KEYMAP_FILE="$WORKDIR/store/keymap.toml" \
  HELM_HOTLIST_FILE="$WORKDIR/store/hotlist.toml" \
  HELM_SESSION_FILE="$WORKDIR/store/session.toml" \
  HELM_CONNECTIONS_FILE="$WORKDIR/store/connections.toml" \
  HELM_QUEUE_DIR="$WORKDIR/queue" \
  WEBKIT_DISABLE_DMABUF_RENDERER=1 \
  HELM_UI_AUTORUN=networking \
  DISPLAY="${DISPLAY:-:0}" \
  "$DESKTOP" "$WORKDIR/src" >"$NETWORKING_OUT" 2>&1
desktop_status=$?
set -e
if [ "$desktop_status" -ne 0 ]; then
  echo "networking autorun must succeed (exit $desktop_status):" >&2
  cat "$NETWORKING_OUT" >&2
  exit 1
fi

networking_line="$(rg -m1 '^NETWORKING_BROADER_DISCOVERY_OK ' "$NETWORKING_OUT" || true)"
if [ -z "$networking_line" ]; then
  echo "expected NETWORKING_BROADER_DISCOVERY_OK field line:" >&2
  cat "$NETWORKING_OUT" >&2
  exit 1
fi
for field in \
  'mdns_extra=true' \
  'ws_computer=true' \
  'device_label=true' \
  'advisory_inert=true' \
  'partial_error=true' \
  'sftp_prefill=true' \
  'late_arrival=true' \
  'event_query=true' \
  'menu_live=true' \
  'discovery_count=4' \
  'smb_correlated=true' \
  'sftp_present=true' \
  'reachable=Available' \
  'unavailable=Unavailable' \
  'drive_error=DriveUnavailable'; do
  if [[ " $networking_line " != *" $field "* ]]; then
    echo "NETWORKING_BROADER_DISCOVERY_OK missing field $field: $networking_line" >&2
    cat "$NETWORKING_OUT" >&2
    exit 1
  fi
done

echo "$networking_line"
