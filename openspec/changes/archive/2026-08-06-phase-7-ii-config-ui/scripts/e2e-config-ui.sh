#!/usr/bin/env bash
# Product loop: phase-7-ii-config-ui task 8.1 — open the Config UI overlay via
# the real `ui.settings_open` path, pick a theme other than the stored one,
# rebind a chord the composed keymap leaves free, and require BOTH a fresh
# `Query::Settings` and a fresh `Query::ResolveChord` to reflect the change
# before CONFIG_UI_OK is printed. Offline: settings / keymap / session / queue
# / src all live under a temp WORKDIR so the real user data dir is untouched.
#
# Mirrors openspec/changes/archive/2026-08-04-phase-2b-ii-locations-menu/scripts/e2e-locations-menu.sh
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

# Release, per docs/running-helm.md: the binary embeds frontend/dist, so the
# build above only reaches the window through this rebuild.
cargo build --release -p helm-desktop
DESKTOP="${CARGO_TARGET_DIR:-${REPO_ROOT}/target}/release/helm-desktop"
test -x "$DESKTOP"

WORKDIR="${REPO_ROOT}/target/e2e-config-ui"
rm -rf "$WORKDIR"
mkdir -p "$WORKDIR/src" "$WORKDIR/store" "$WORKDIR/queue"
for i in $(seq 1 12); do
  printf 'x' >"$WORKDIR/src/entry_${i}.txt"
done

STORE="${WORKDIR}/store/settings.toml"
KEYMAP="${WORKDIR}/store/keymap.toml"
# `first_run_seen` dismisses the intro so the Config UI is the chrome under
# test; the pinned theme is what the run must be seen to move away from. The
# keymap file deliberately does NOT exist yet — a missing override file is an
# empty override document, and the run has to create it.
printf 'version = 1\n[ui]\ntheme = "dark"\nfirst_run_seen = true\n' >"$STORE"

OUT="${WORKDIR}/config-ui.out"
set +e
timeout 90 env \
  HELM_SETTINGS_FILE="$STORE" \
  HELM_KEYMAP_FILE="$KEYMAP" \
  HELM_SESSION_FILE="${WORKDIR}/store/session.toml" \
  HELM_QUEUE_DIR="${WORKDIR}/queue" \
  WEBKIT_DISABLE_DMABUF_RENDERER=1 \
  HELM_UI_AUTORUN=config-ui \
  DISPLAY="${DISPLAY:-:0}" \
  "$DESKTOP" "$WORKDIR/src" >"$OUT" 2>&1
code=$?
set -e

if [ "$code" -ne 0 ]; then
  echo "config-ui autorun must succeed (exit $code):" >&2
  cat "$OUT" >&2
  exit 1
fi

rg -q '^CONFIG_UI_OK ' "$OUT" || {
  echo "expected CONFIG_UI_OK token:" >&2
  cat "$OUT" >&2
  exit 1
}

line="$(rg -m1 '^CONFIG_UI_OK ' "$OUT")"
field() { printf '%s\n' "$line" | sed -n "s/.* $1=\([^ ]*\).*/\1/p"; }
theme_before="$(field theme_before)"
theme_after="$(field theme_after)"
data_theme="$(field data_theme)"
chord="$(field chord)"
command_id="$(field command)"
resolves_to="$(field resolves_to)"

for name in theme_before theme_after data_theme chord command_id resolves_to; do
  if [ -z "${!name}" ]; then
    echo "CONFIG_UI_OK line is missing $name: $line" >&2
    exit 1
  fi
done

# The token's own claims, re-checked here rather than trusted: the theme moved
# and reached the DOM, and the rebound chord reaches the command it named.
if [ "$theme_after" = "$theme_before" ] || [ "$data_theme" != "$theme_after" ]; then
  echo "expected the theme to move and data-theme to follow it: $line" >&2
  exit 1
fi
if [ "$resolves_to" != "$command_id" ]; then
  echo "expected the rebound chord to resolve to the command it was bound to: $line" >&2
  exit 1
fi

# …and the two stores on disk, which is what "survives a restart" rests on.
rg -q "^theme = \"$theme_after\"" "$STORE" || {
  echo "settings.toml does not hold the picked theme:" >&2
  cat "$STORE" >&2
  exit 1
}
# `-F`: a chord is full of regex metacharacters (`Ctrl+Alt+F9`), and as a
# pattern `Ctrl+` means "Ctr" followed by one or more "l" — which silently
# fails to match the very line it is looking for.
rg -qF "chord = \"$chord\"" "$KEYMAP" || {
  echo "keymap.toml does not hold the rebound chord:" >&2
  cat "$KEYMAP" 2>/dev/null >&2 || echo "(no keymap file was ever written)" >&2
  exit 1
}

rm -rf "$WORKDIR"

echo CONFIG_UI_OK
