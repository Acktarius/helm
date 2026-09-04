#!/usr/bin/env bash
# Real-desktop autorun for the stalled-listing Cancel and Retry loop.
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../../../.." && pwd)"
DESKTOP="$REPO_ROOT/target/debug/helm-desktop"
test -x "$DESKTOP"

PLAYWRIGHT_SOCKET="/tmp/helm-playwright.sock"
WORKDIR="$(mktemp -d /tmp/helm-listing-stall.XXXXXX)"
cleanup() {
  rm -f -- "$PLAYWRIGHT_SOCKET"
  case "$WORKDIR" in
    /tmp/helm-listing-stall.*) rm -rf -- "$WORKDIR" ;;
    *) echo "refusing to remove unexpected workdir: $WORKDIR" >&2 ;;
  esac
}
trap cleanup EXIT

LISTING="$WORKDIR/listing"
STORE="$WORKDIR/store"
mkdir -p "$LISTING" "$STORE/queue"
for name in alpha.txt beta.txt gamma-dir-marker.txt; do
  printf '%s\n' "$name" >"$LISTING/$name"
done
printf 'version = 1\n[ui]\ntheme = "dark"\nfirst_run_seen = true\n' >"$STORE/settings.toml"

display_runner=()
if command -v xvfb-run >/dev/null 2>&1; then
  display_runner=(xvfb-run -a)
elif ! command -v xdpyinfo >/dev/null 2>&1 || ! xdpyinfo >/dev/null 2>&1; then
  echo "no usable X display and xvfb-run is unavailable" >&2
  exit 1
fi

# A developer may already have Helm or another WebKit app on the desktop
# session bus. Keep the real-display fallback on its own bus so those apps
# cannot make GTK startup intermittently wait forever. CI uses xvfb instead.
session_runner=()
if [ "${#display_runner[@]}" -eq 0 ] && command -v dbus-run-session >/dev/null 2>&1; then
  session_runner=(dbus-run-session --)
fi

OUTPUT="$WORKDIR/desktop.out"
rm -f -- "$PLAYWRIGHT_SOCKET"
set +e
timeout 120 "${display_runner[@]}" "${session_runner[@]}" env \
  HELM_SESSION_FILE="$STORE/session.toml" \
  HELM_SETTINGS_FILE="$STORE/settings.toml" \
  HELM_KEYMAP_FILE="$STORE/keymap.toml" \
  HELM_HOTLIST_FILE="$STORE/hotlist.toml" \
  HELM_CONNECTIONS_FILE="$STORE/connections.toml" \
  HELM_QUEUE_DIR="$STORE/queue" \
  HELM_E2E_LIST_STALL_PATH="$LISTING" \
  HELM_UI_AUTORUN=listing-stall \
  WEBKIT_DISABLE_DMABUF_RENDERER=1 \
  "$DESKTOP" "$LISTING" >"$OUTPUT" 2>&1
desktop_status=$?
set -e

cat "$OUTPUT"
if [ "$desktop_status" -ne 0 ]; then
  echo "listing-stall autorun failed (exit $desktop_status)" >&2
  exit "$desktop_status"
fi
