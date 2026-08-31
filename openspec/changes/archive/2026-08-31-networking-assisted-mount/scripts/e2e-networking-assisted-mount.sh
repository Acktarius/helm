#!/usr/bin/env bash
# Deterministic real-desktop proof for discovered SMB assistance. The fixture
# uses fake discovery and a FakeOpener, so this never contacts the LAN or opens
# a host program.
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../../../.." && pwd)"
cd "$REPO_ROOT"
test -f Cargo.toml

command -v xdpyinfo >/dev/null 2>&1 && xdpyinfo >/dev/null 2>&1 || {
  echo "no usable X display (DISPLAY=${DISPLAY:-unset}) — this loop drives a real window" >&2
  exit 1
}

pushd apps/helm-desktop/frontend >/dev/null
test -d node_modules || npm ci
npm exec vitest run src/networking-assisted-mount-autorun.source.test.ts
npm run build
popd >/dev/null

cargo build --release -p helm-desktop --features e2e-testing
DESKTOP="${CARGO_TARGET_DIR:-${REPO_ROOT}/target}/release/helm-desktop"
test -x "$DESKTOP"

cargo build -p helm-cli
CLI="${CARGO_TARGET_DIR:-${REPO_ROOT}/target}/debug/helm-cli"
test -x "$CLI"

mkdir -p "${REPO_ROOT}/target"
WORKDIR="$(mktemp -d "${REPO_ROOT}/target/e2e-networking-assisted-mount.XXXXXX")"
cleanup() {
  case "$WORKDIR" in
    "${REPO_ROOT}/target/e2e-networking-assisted-mount."*) rm -rf -- "$WORKDIR" ;;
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

assisted_line="$(rg -m1 '^NETWORKING_ASSISTED_MOUNT_OK ' "$NETWORKING_OUT" || true)"
if [ -z "$assisted_line" ]; then
  echo "expected NETWORKING_ASSISTED_MOUNT_OK field line:" >&2
  cat "$NETWORKING_OUT" >&2
  exit 1
fi
for field in \
  'dialog=true' \
  'plan=true' \
  'copied=true' \
  'opened=true' \
  'credentials=false' \
  'state_unchanged=true' \
  'url=smb://assist-nas.local/Team%20Files'; do
  if [[ " $assisted_line " != *" $field "* ]]; then
    echo "NETWORKING_ASSISTED_MOUNT_OK missing field $field: $assisted_line" >&2
    cat "$NETWORKING_OUT" >&2
    exit 1
  fi
done

broader_line="$(rg -m1 '^NETWORKING_BROADER_DISCOVERY_OK ' "$NETWORKING_OUT" || true)"
if [[ " $broader_line " != *' discovery_count=5 '* ]]; then
  echo "broader-discovery proof missing updated count: $broader_line" >&2
  cat "$NETWORKING_OUT" >&2
  exit 1
fi

pushd apps/helm-desktop/frontend >/dev/null
HELM_DESKTOP_BIN="$DESKTOP" npm run test:e2e -- e2e/networking-assisted-mount.spec.ts
popd >/dev/null

echo "$broader_line"
echo "$assisted_line"
