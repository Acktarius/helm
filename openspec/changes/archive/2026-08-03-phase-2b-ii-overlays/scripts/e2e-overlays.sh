#!/usr/bin/env bash
# Product loop: phase-2b-ii-overlays — open the command palette via the real
# `palette.open` path, pick `hotlist.add` (domain side effect), assert a fresh
# `Query::Hotlist` grew, print OVERLAYS_UI_OK. Offline: settings / queue / src
# live under a temp WORKDIR so the real user data dir is never touched.
#
# Mirrors openspec/changes/archive/2026-08-02-phase-7-ux-polish/scripts/e2e-desktop-theming.sh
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
# overlays path (same store pattern as the theming e2e).
cargo build -p helm-cli
CLI="${CARGO_TARGET_DIR:-${REPO_ROOT}/target}/debug/helm-cli"
test -x "$CLI"

WORKDIR="${REPO_ROOT}/target/e2e-overlays"
rm -rf "$WORKDIR"
mkdir -p "$WORKDIR/src" "$WORKDIR/store" "$WORKDIR/queue"
for i in $(seq 1 30); do
  printf 'x' >"$WORKDIR/src/entry_${i}.txt"
done

STORE="${WORKDIR}/store/settings.toml"
# Dismiss intro so palette/hotlist overlays are the chrome under test.
"$CLI" settings --store "$STORE" set ui.first_run_seen true >/dev/null

OUT="${WORKDIR}/overlays.out"
set +e
timeout 60 env \
  HELM_SETTINGS_FILE="$STORE" \
  HELM_QUEUE_DIR="${WORKDIR}/queue" \
  WEBKIT_DISABLE_DMABUF_RENDERER=1 \
  HELM_UI_AUTORUN=overlays \
  DISPLAY="${DISPLAY:-:0}" \
  "$DESKTOP" "$WORKDIR/src" >"$OUT" 2>&1
code=$?
set -e

if [ "$code" -ne 0 ]; then
  echo "overlays autorun must succeed (exit $code):" >&2
  cat "$OUT" >&2
  exit 1
fi

rg -q '^OVERLAYS_UI_OK ' "$OUT" || {
  echo "expected OVERLAYS_UI_OK token:" >&2
  cat "$OUT" >&2
  exit 1
}

# Domain side effect: before=0 after≥1 on a fresh hotlist.
rg -q '^OVERLAYS_UI_OK before=0 after=[1-9][0-9]*$' "$OUT" || {
  echo "expected hotlist growth in OVERLAYS_UI_OK line:" >&2
  cat "$OUT" >&2
  exit 1
}

rm -rf "$WORKDIR"

echo OVERLAYS_UI_OK
