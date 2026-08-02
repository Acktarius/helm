#!/usr/bin/env bash
# Product loop: text / hex / image-meta viewer + large-file bounded window.
# Offline (local disk only). Asserts domain window content / meta, not mere exit 0.
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../../../.." && pwd)"
cd "$REPO_ROOT"

cargo build -p helm-cli
TARGET_DIR="${CARGO_TARGET_DIR:-${REPO_ROOT}/target}"
CLI="${TARGET_DIR}/debug/helm-cli"
test -x "$CLI"

WORKDIR="${REPO_ROOT}/target/e2e-viewer"
rm -rf "$WORKDIR"
mkdir -p "$WORKDIR"

printf 'alpha\nbeta\ngamma\n' >"$WORKDIR/notes.txt"
printf 'ABC' >"$WORKDIR/bin.dat"

# Minimal valid 2×3 PNG (IHDR + IEND), base64-decoded — same fixture as
# helm-core viewer / helm-cli viewer integration tests.
printf '%s' \
  'iVBORw0KGgoAAAANSUhEUgAAAAIAAAADCAIAAAA2iEnWAAAAAElFTkSuQmCC' \
  | base64 -d >"$WORKDIR/tiny.png"

# --- text view ---
TEXT_OUT="${WORKDIR}/text.out"
"$CLI" view "$WORKDIR/notes.txt" --mode text --offset 0 --len 10 >"$TEXT_OUT"
rg -q 'alpha' "$TEXT_OUT"
rg -q 'beta' "$TEXT_OUT"
rg -q 'gamma' "$TEXT_OUT"

# --- viewer alias ---
ALIAS_OUT="${WORKDIR}/alias.out"
"$CLI" viewer "$WORKDIR/notes.txt" --mode text --len 2 >"$ALIAS_OUT"
rg -q 'alpha' "$ALIAS_OUT"

# --- hex view ---
HEX_OUT="${WORKDIR}/hex.out"
"$CLI" view "$WORKDIR/bin.dat" --mode hex --len 1 >"$HEX_OUT"
rg -q '41' "$HEX_OUT"
rg -q '42' "$HEX_OUT"
rg -q '43' "$HEX_OUT"

# --- image meta ---
IMG_OUT="${WORKDIR}/image.out"
"$CLI" view "$WORKDIR/tiny.png" --mode image >"$IMG_OUT"
rg -qi 'png' "$IMG_OUT"
rg -q 'width=2' "$IMG_OUT"
rg -q 'height=3' "$IMG_OUT"

# --- large-file bound: ~16 MiB real file, first window only ---
# Core unit tests already prove 2 GB FakeVfs zeros; here we prove the CLI
# product path completes a bounded window on a moderately large real file.
LARGE="${WORKDIR}/large.txt"
# 16 MiB of "lineNNNN\n" style content would be huge to generate line-by-line;
# write a leading unique marker + zeros padding + trailing marker so the first
# text window is assertable without materialising millions of lines.
{
  printf 'LARGE_HEAD_MARKER\n'
  # ~16 MiB of zeros (no newlines → one ultra-long line, capped by viewer).
  dd if=/dev/zero bs=1M count=16 status=none
  printf '\nLARGE_TAIL_MARKER\n'
} >"$LARGE"
LARGE_OUT="${WORKDIR}/large.out"
"$CLI" view "$LARGE" --mode text --offset 0 --len 5 >"$LARGE_OUT"
rg -q 'LARGE_HEAD_MARKER' "$LARGE_OUT"
# Command completed (set -e) and first-window domain content present — the
# viewer must not need to load the whole 16 MiB+ file into the output.

# --- workspace: view.open → query view ---
NOTES_VP="$(realpath "$WORKDIR/notes.txt")"
SCRIPT_WS="${WORKDIR}/ws-view.txt"
{
  printf 'exec view.open {"path":"%s","mode":"text"}\n' "$NOTES_VP"
  echo 'query view'
} >"$SCRIPT_WS"
WS_OUT="${WORKDIR}/ws-view.out"
"$CLI" workspace --root "$WORKDIR" <"$SCRIPT_WS" >"$WS_OUT" 2>&1 || {
  echo "workspace view.open / query view failed:" >&2
  cat "$WS_OUT" >&2
  exit 1
}
rg -q 'alpha' "$WS_OUT"
rg -q 'beta' "$WS_OUT"

echo VIEWER_E2E_OK
