#!/usr/bin/env bash
# Product loop: phase-2b-ii-locations-menu — open the locations overlay via
# the real `panel.drive_menu` path, pick a location whose root differs from
# the left pane path, assert a fresh `Query::Workspace` shows that root,
# print LOCATIONS_MENU_UI_OK. Offline: settings / queue / src live under a
# temp WORKDIR so the real user data dir is never touched.
#
# Mirrors openspec/changes/archive/2026-08-03-phase-2b-ii-overlays/scripts/e2e-overlays.sh
# (build release desktop, drive HELM_UI_AUTORUN against a real X window).
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../../../.." && pwd)"
cd "$REPO_ROOT"
test -f Cargo.toml

command -v xdpyinfo >/dev/null 2>&1 && xdpyinfo >/dev/null 2>&1 || {
  echo "no usable X display (DISPLAY=${DISPLAY:-unset}) — this loop drives a real window" >&2
  exit 1
}

# -- build what we need -------------------------------------------------
pushd apps/helm-desktop/frontend >/dev/null
test -d node_modules || npm ci
npm run build
popd >/dev/null

# Release, per docs/running-helm.md: the binary embeds frontend/dist.
cargo build --release -p helm-desktop
DESKTOP="${CARGO_TARGET_DIR:-${REPO_ROOT}/target}/release/helm-desktop"
test -x "$DESKTOP"

# helm-cli seeds first_run_seen so the intro dialog does not cover the
# locations path (same store pattern as the overlays e2e).
cargo build -p helm-cli
CLI="${CARGO_TARGET_DIR:-${REPO_ROOT}/target}/debug/helm-cli"
test -x "$CLI"

WORKDIR="${REPO_ROOT}/target/e2e-locations-menu"
rm -rf "$WORKDIR"
mkdir -p "$WORKDIR/src" "$WORKDIR/store" "$WORKDIR/queue"
for i in $(seq 1 30); do
  printf 'x' >"$WORKDIR/src/entry_${i}.txt"
done

STORE="${WORKDIR}/store/settings.toml"
# Dismiss intro so the locations overlay is the chrome under test.
"$CLI" settings --store "$STORE" set ui.first_run_seen true >/dev/null

OUT="${WORKDIR}/locations-menu.out"
set +e
timeout 60 env \
  HELM_SETTINGS_FILE="$STORE" \
  HELM_QUEUE_DIR="${WORKDIR}/queue" \
  WEBKIT_DISABLE_DMABUF_RENDERER=1 \
  HELM_UI_AUTORUN=locations-menu \
  DISPLAY="${DISPLAY:-:0}" \
  "$DESKTOP" "$WORKDIR/src" >"$OUT" 2>&1
code=$?
set -e

if [ "$code" -ne 0 ]; then
  echo "locations-menu autorun must succeed (exit $code):" >&2
  cat "$OUT" >&2
  exit 1
fi

rg -q '^LOCATIONS_MENU_UI_OK ' "$OUT" || {
  echo "expected LOCATIONS_MENU_UI_OK token:" >&2
  cat "$OUT" >&2
  exit 1
}

# Domain side effect: after equals chosen and differs from before.
# Paths are VPath display forms (no spaces in this fixture); parse fields.
line="$(rg -m1 '^LOCATIONS_MENU_UI_OK ' "$OUT")"
before="$(printf '%s\n' "$line" | sed -n 's/.* before=\([^ ]*\).*/\1/p')"
after="$(printf '%s\n' "$line" | sed -n 's/.* after=\([^ ]*\).*/\1/p')"
chosen="$(printf '%s\n' "$line" | sed -n 's/.* chosen=\([^ ]*\).*/\1/p')"
if [ -z "$before" ] || [ -z "$after" ] || [ -z "$chosen" ]; then
  echo "expected LOCATIONS_MENU_UI_OK before=… after=… chosen=… line:" >&2
  cat "$OUT" >&2
  exit 1
fi
if [ "$after" != "$chosen" ] || [ "$after" = "$before" ]; then
  echo "expected pane path to become chosen root (before≠after=chosen): $line" >&2
  cat "$OUT" >&2
  exit 1
fi

rm -rf "$WORKDIR"

echo LOCATIONS_MENU_UI_OK
