#!/usr/bin/env bash
# Product loop: the desktop-shell spec's theming + first-run scenarios, driven
# against a real window on a real X display — not a headless stub. Offline:
# every settings store, queue dir and source tree lives under a temp WORKDIR,
# so the real user data dir is never touched. Asserts domain side effects (a
# machine-readable token AND, where the store is on disk, the TOML file
# itself) — not mere exit 0.
#
# Three sub-loops, matching the three things F23 needed settled:
#
#  1. intro   — HELM_UI_AUTORUN=intro (task 8.3, already shipped): a real
#               dismissal writes first_run_seen to disk. Re-run three ways
#               (fresh, already-dismissed, unwritable store) so the exit code
#               is a real assertion, not a coin flip a stub could pass.
#  2. theme-A — F23 route 1 (Part A): a theme persisted via `helm-cli` before
#               the process starts reaches `data-theme` on cold boot. Proves
#               *the persisted theme reaches the DOM*; it does NOT prove "no
#               wrong-theme frame" (a frame-timing claim with no runtime
#               evidence — see `acceptance.rs`'s `resolved_theme` doc comment
#               and `docs/MVP-PLAN.md`'s Phase 2B-ii note).
#  3. theme-B — F23 route 2 (Part B): execute("ui.theme_cycle") — the real
#               command-dispatch path a keybinding would reach, since
#               ui.theme_cycle ships with no default binding by deliberate
#               task-4.1 design — changes data-theme with NO restart. This is
#               the "Theme command applies live" scenario Part A cannot touch.
#
# F23 itself stays OPEN: no user input can reach ui.theme_cycle in the shipped
# desktop (no binding, no command palette). This script proves the dispatch
# and live-reapply wiring are real; it does not make the command reachable.
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../../../.." && pwd)"
cd "$REPO_ROOT"
test -f Cargo.toml

command -v xdpyinfo >/dev/null 2>&1 && xdpyinfo >/dev/null 2>&1 || {
  echo "no usable X display (DISPLAY=${DISPLAY:-unset}) — this loop drives a real window" >&2
  exit 1
}

# -- build what we need -------------------------------------------------
cargo build -p helm-cli
CLI="${CARGO_TARGET_DIR:-${REPO_ROOT}/target}/debug/helm-cli"
test -x "$CLI"

pushd apps/helm-desktop/frontend >/dev/null
test -d node_modules || npm ci
npm run build
popd >/dev/null

# Release, per docs/running-helm.md: the binary embeds frontend/dist, and a
# debug build's frame numbers are not representative of anything.
cargo build --release -p helm-desktop
DESKTOP="${CARGO_TARGET_DIR:-${REPO_ROOT}/target}/release/helm-desktop"
test -x "$DESKTOP"

WORKDIR="${REPO_ROOT}/target/e2e-desktop-theming"
rm -rf "$WORKDIR"
mkdir -p "$WORKDIR/src" "$WORKDIR/store" "$WORKDIR/queue" "$WORKDIR/unwritable-store"
# Enough entries that the acceptance run's "window must be full" check
# (rows_rendered >= min(total, 20)) has real content to render.
for i in $(seq 1 30); do
  printf 'x' >"$WORKDIR/src/entry_${i}.txt"
done
chmod 555 "$WORKDIR/unwritable-store"

STORE="${WORKDIR}/store/settings.toml"
UNWRITABLE_STORE="${WORKDIR}/unwritable-store/settings.toml"

run_desktop() {
  # $1 = timeout seconds, $2 = HELM_UI_AUTORUN value, $3 = settings file,
  # $4 = output file. Exit code is the desktop process's (or 124 on timeout).
  local secs="$1" mode="$2" settings="$3" out="$4"
  set +e
  timeout "$secs" env \
    HELM_SETTINGS_FILE="$settings" \
    HELM_QUEUE_DIR="${WORKDIR}/queue" \
    WEBKIT_DISABLE_DMABUF_RENDERER=1 \
    HELM_UI_AUTORUN="$mode" \
    DISPLAY="${DISPLAY:-:0}" \
    "$DESKTOP" "$WORKDIR/src" >"$out" 2>&1
  local code=$?
  set -e
  return "$code"
}

# === 1. intro (task 8.3, shipped — used as-is; re-verified here as part of
#     the closed loop rather than assumed) ================================

# -- fresh store (no file → schema default first_run_seen=false): a real
#    dismissal must persist the flag and exit 0. --
rm -f "$STORE"
OUT1="${WORKDIR}/intro-fresh.out"
if ! run_desktop 30 intro "$STORE" "$OUT1"; then
  echo "intro autorun on a fresh store must succeed:" >&2
  cat "$OUT1" >&2
  exit 1
fi
rg -q '^INTRO_UI_OK$' "$OUT1"
rg -q 'first_run_seen = true' "$STORE"

# -- same store, now already-dismissed: the intro never mounts
#    (shouldShowIntro is false), introDismiss is never exposed, and the
#    autorun's own 30s deadline reports failure. A stub that always printed
#    INTRO_UI_OK would pass the case above AND wrongly pass this one — this
#    is the assertion that catches it. --
OUT2="${WORKDIR}/intro-already-seen.out"
if run_desktop 40 intro "$STORE" "$OUT2"; then
  echo "intro autorun must fail when first_run_seen is already true:" >&2
  cat "$OUT2" >&2
  exit 1
fi
rg -q 'did not persist first_run_seen' "$OUT2"

# -- unwritable settings dir: the dialog can still close (its own `.close()`
#    always flips `open`), but the `UpdateSettings` write fails closed and
#    the re-query after dismissal must not read back true. --
OUT3="${WORKDIR}/intro-unwritable.out"
if run_desktop 40 intro "$UNWRITABLE_STORE" "$OUT3"; then
  echo "intro autorun must fail when the settings store is unwritable:" >&2
  cat "$OUT3" >&2
  exit 1
fi
rg -q 'did not persist first_run_seen' "$OUT3"

# === 2. F23 route 1 (Part A): a theme persisted before boot reaches the DOM
#     before first render =================================================

rm -f "$STORE"
"$CLI" settings --store "$STORE" set ui.theme night-helm >/dev/null

OUT4="${WORKDIR}/theme-boot.out"
if ! run_desktop 60 1 "$STORE" "$OUT4"; then
  echo "acceptance run with a preset theme must pass:" >&2
  cat "$OUT4" >&2
  exit 1
fi
rg -q '"passed":true' "$OUT4"
rg -q '"resolved_theme":"night-helm"' "$OUT4"

# === 3. F23 route 2 (Part B): execute("ui.theme_cycle") — the real dispatch
#     path a keybinding would reach — flips data-theme with NO restart ======

# -- from the schema default (system → no attribute): core's documented
#    cycle (settings.rs: system → dark → light → night-helm → system) must
#    advance exactly one step, and the live shell must show it without a
#    relaunch. before=none / after=dark are exact values observed from a real
#    run against this exact build, not assumed from spec prose. --
rm -f "$STORE"
OUT5="${WORKDIR}/theme-cycle-from-system.out"
if ! run_desktop 30 theme-cycle "$STORE" "$OUT5"; then
  echo "theme-cycle autorun from the default (system) theme must succeed:" >&2
  cat "$OUT5" >&2
  exit 1
fi
rg -q '^THEME_CYCLE_UI_OK before=none after=dark$' "$OUT5"
rg -q 'theme = "dark"' "$STORE"

# -- wrap-around: night-helm → system, which resolves to NO data-theme
#    attribute at all. Exercises the "after" side of the none/some format
#    that the first case's "before" side did not, and confirms the assertion
#    is not coincidentally tied to "dark" as a hardcoded special case. --
"$CLI" settings --store "$STORE" set ui.theme night-helm >/dev/null
OUT6="${WORKDIR}/theme-cycle-wraps.out"
if ! run_desktop 30 theme-cycle "$STORE" "$OUT6"; then
  echo "theme-cycle autorun wrap-around (night-helm -> system) must succeed:" >&2
  cat "$OUT6" >&2
  exit 1
fi
rg -q '^THEME_CYCLE_UI_OK before=night-helm after=none$' "$OUT6"
rg -q 'theme = "system"' "$STORE"

chmod 755 "$WORKDIR/unwritable-store"
rm -rf "$WORKDIR"

echo DESKTOP_E2E_OK
