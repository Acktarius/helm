#!/usr/bin/env bash
# Product loop: bounded viewer search/navigation through the real helm-cli.
# The FIFO gates make moving search state observable without timing guesses.
set -euo pipefail

REPO_ROOT="$(git -C "$(dirname "${BASH_SOURCE[0]}")" rev-parse --show-toplevel)"
cd "$REPO_ROOT"
test -f Cargo.toml

cargo build -p helm-cli
TARGET_DIR="${CARGO_TARGET_DIR:-${REPO_ROOT}/target}"
CLI="${TARGET_DIR}/debug/helm-cli"
test -x "$CLI"

WORKDIR="$(mktemp -d "${REPO_ROOT}/target/e2e-viewer-search.XXXXXX")"
ROOT="$WORKDIR/root"
mkdir -p "$ROOT"

PROGRESS_PID_LOCAL=""
PROGRESS_TEE_PID=""
PROGRESS_WRITER_PID=""
RETARGET_PID_LOCAL=""
RETARGET_TEE_PID=""
RETARGET_WRITER_PID=""

cleanup_processes() {
  local pid
  for pid in \
    "$PROGRESS_WRITER_PID" "$PROGRESS_PID_LOCAL" "$PROGRESS_TEE_PID" \
    "$RETARGET_WRITER_PID" "$RETARGET_PID_LOCAL" "$RETARGET_TEE_PID"; do
    if [ -n "$pid" ] && kill -0 "$pid" 2>/dev/null; then
      kill "$pid" 2>/dev/null || true
    fi
  done
}

cleanup_workdir() {
  case "$WORKDIR" in
    "$REPO_ROOT"/target/e2e-viewer-search.??????)
      rm -rf -- "$WORKDIR"
      ;;
    *)
      echo "VIEWER_SEARCH_E2E cleanup refused unexpected workdir: $WORKDIR" >&2
      ;;
  esac
}

cleanup() {
  cleanup_processes
  cleanup_workdir
}
trap cleanup EXIT

fail() {
  echo "VIEWER_SEARCH_E2E FAILED: $1" >&2
  if [ -n "${2:-}" ] && [ -f "$2" ]; then
    sed -n '1,260p' "$2" >&2
  fi
  exit 1
}

wait_for_text() {
  local file="$1"
  local text="$2"
  local label="$3"
  local attempt
  for attempt in $(seq 1 400); do
    if grep -Fq -- "$text" "$file" 2>/dev/null; then
      return 0
    fi
    sleep 0.05
  done
  fail "timed out waiting for $label ($text)" "$file"
}

wait_for_file() {
  local file="$1"
  local label="$2"
  local attempt
  for attempt in $(seq 1 400); do
    if [ -e "$file" ]; then
      return 0
    fi
    sleep 0.05
  done
  fail "timed out waiting for $label ($file)"
}

F3_FILE="$ROOT/a-f3.txt"
QV_FILE="$ROOT/b-quick-view.txt"
F3_NEEDLE="F3_REPEAT"
QV_NEEDLE="QV_REPEAT"
printf 'zero\n%s first\nplain\nGOTO_TARGET %s second\nplain\n%s last\n' \
  "$F3_NEEDLE" "$F3_NEEDLE" "$F3_NEEDLE" >"$F3_FILE"
: >"$QV_FILE"
for line in $(seq 1 120); do
  case "$line" in
    3|8|96) printf '%s line %s\n' "$QV_NEEDLE" "$line" ;;
    40) printf 'QV_GOTO_TARGET line %s\n' "$line" ;;
    *) printf 'plain quick-view line %s\n' "$line" ;;
  esac
done >"$QV_FILE"

# Expected byte/line positions come from the fixture just written.
F3_FIRST_BYTE="$(grep -Fbo "$F3_NEEDLE" "$F3_FILE" | head -n 1 | cut -d: -f1)"
F3_LAST_BYTE="$(grep -Fbo "$F3_NEEDLE" "$F3_FILE" | tail -n 1 | cut -d: -f1)"
QV_FIRST_BYTE="$(grep -Fbo "$QV_NEEDLE" "$QV_FILE" | head -n 1 | cut -d: -f1)"
QV_LAST_BYTE="$(grep -Fbo "$QV_NEEDLE" "$QV_FILE" | tail -n 1 | cut -d: -f1)"
GOTO_LINE="$(grep -Fn 'GOTO_TARGET' "$F3_FILE" | cut -d: -f1)"
QV_GOTO_LINE="$(grep -Fn 'QV_GOTO_TARGET' "$QV_FILE" | cut -d: -f1)"
test "$F3_FIRST_BYTE" != "$F3_LAST_BYTE"
test "$QV_FIRST_BYTE" != "$QV_LAST_BYTE"

DOMAIN_OUT="$WORKDIR/domain.out"
"$CLI" workspace --root "$ROOT" \
  --session-store "$WORKDIR/domain-session.toml" \
  --settings-store "$WORKDIR/domain-settings.toml" \
  --hotlist-store "$WORKDIR/domain-hotlist.toml" \
  --connections-store "$WORKDIR/domain-connections.toml" \
  --fake-credentials --no-auto-reconnect >"$DOMAIN_OUT" 2>&1 <<EOF
wait
exec view.open {"path":"$F3_FILE","mode":"text"}
exec view.search {"needle":"$F3_NEEDLE","match_case":true}
exec view.search_previous {"wrap":true}
query view
exec view.search_next {"wrap":true}
query view
exec view.goto_line {"line":$GOTO_LINE}
query view
exec cursor.to {"index":1}
exec view.quick_toggle
exec view.search {"target":"quick-view","needle":"$QV_NEEDLE","match_case":true}
exec view.search_previous {"target":"quick-view","wrap":true}
query quick-view
exec view.search_next {"target":"quick-view","wrap":true}
query quick-view
exec view.goto_line {"target":"quick-view","line":$QV_GOTO_LINE}
query quick-view
EOF

grep -Fq "wrapped=true needle=\"$F3_NEEDLE\"" "$DOMAIN_OUT" \
  || fail "F3 wrap was not reported" "$DOMAIN_OUT"
grep -Fq "viewer_match: byte_start=$F3_LAST_BYTE" "$DOMAIN_OUT" \
  || fail "F3 previous did not wrap to the last fixture match" "$DOMAIN_OUT"
grep -Fq "viewer_match: byte_start=$F3_FIRST_BYTE" "$DOMAIN_OUT" \
  || fail "F3 next did not wrap to the first fixture match" "$DOMAIN_OUT"
grep -Fq "target_line_one_based=$GOTO_LINE" "$DOMAIN_OUT" \
  || fail "one-based goto did not publish the fixture target" "$DOMAIN_OUT"
grep -Fq "wrapped=true needle=\"$QV_NEEDLE\"" "$DOMAIN_OUT" \
  || fail "Quick View wrap was not reported" "$DOMAIN_OUT"
grep -Fq "viewer_match: byte_start=$QV_LAST_BYTE" "$DOMAIN_OUT" \
  || fail "Quick View previous did not wrap to the last fixture match" "$DOMAIN_OUT"
grep -Fq "viewer_match: byte_start=$QV_FIRST_BYTE" "$DOMAIN_OUT" \
  || fail "Quick View next did not wrap to the first fixture match" "$DOMAIN_OUT"
grep -Fq "target_line_one_based=$QV_GOTO_LINE" "$DOMAIN_OUT" \
  || fail "targeted Quick View goto did not publish its one-based landing" "$DOMAIN_OUT"
grep -Fq "QV_GOTO_TARGET line $QV_GOTO_LINE" "$DOMAIN_OUT" \
  || fail "targeted Quick View goto did not land the fixture line in its query window" "$DOMAIN_OUT"

# Start a long-lived workspace whose stdout is copied to a file while commands
# are sent on fd 3. Search re-opens the same path, so swapping the path for a
# FIFO parks only the background worker; the command loop remains responsive.
PROGRESS_FILE="$ROOT/c-progress.txt"
PROGRESS_BODY='progress-ready-marker
second line
'
printf '%s' "$PROGRESS_BODY" >"$PROGRESS_FILE"
PROGRESS_BYTES="$(wc -c <"$PROGRESS_FILE" | tr -d ' ')"
PROGRESS_OUT="$WORKDIR/progress.out"
coproc PROGRESS_WS {
  "$CLI" workspace --root "$ROOT" \
    --session-store "$WORKDIR/progress-session.toml" \
    --settings-store "$WORKDIR/progress-settings.toml" \
    --hotlist-store "$WORKDIR/progress-hotlist.toml" \
    --connections-store "$WORKDIR/progress-connections.toml" \
    --fake-credentials --no-auto-reconnect 2>&1
}
PROGRESS_PID_LOCAL="$PROGRESS_WS_PID"
PROGRESS_COPROC_IN="${PROGRESS_WS[1]}"
PROGRESS_COPROC_OUT="${PROGRESS_WS[0]}"
exec 3>&"$PROGRESS_COPROC_IN"
exec 4<&"$PROGRESS_COPROC_OUT"
exec {PROGRESS_COPROC_IN}>&-
exec {PROGRESS_COPROC_OUT}<&-
tee "$PROGRESS_OUT" <&4 >/dev/null &
PROGRESS_TEE_PID=$!
printf 'exec view.open {"path":"%s","mode":"text"}\nquery view\n' "$PROGRESS_FILE" >&3
wait_for_text "$PROGRESS_OUT" 'progress-ready-marker' 'initial F3 window'

rm "$PROGRESS_FILE"
mkfifo "$PROGRESS_FILE"
PROGRESS_READY="$WORKDIR/progress-writer-ready"
PROGRESS_RELEASE="$WORKDIR/progress-writer-release"
(
  exec 5>"$PROGRESS_FILE"
  : >"$PROGRESS_READY"
  while [ ! -e "$PROGRESS_RELEASE" ]; do sleep 0.05; done
  printf '%s' "$PROGRESS_BODY" >&5
) &
PROGRESS_WRITER_PID=$!
printf 'exec-nowait view.search {"needle":"missing-progress-token"}\n' >&3
wait_for_file "$PROGRESS_READY" 'FIFO search reader'
rm "$PROGRESS_FILE"
printf '%s' "$PROGRESS_BODY" >"$PROGRESS_FILE"
printf 'query view\n' >&3
wait_for_text "$PROGRESS_OUT" 'phase=searching' 'published F3 search progress'
grep -Eq "phase=searching bytes_scanned=[0-9]+ total_bytes=$PROGRESS_BYTES" "$PROGRESS_OUT" \
  || fail "searching state did not report fixture-derived progress bounds" "$PROGRESS_OUT"
printf 'wait\nquery view\n' >&3
: >"$PROGRESS_RELEASE"
wait "$PROGRESS_WRITER_PID"
wait_for_text "$PROGRESS_OUT" 'phase=not-found' 'settled F3 search'
grep -Fq "phase=not-found bytes_scanned=$PROGRESS_BYTES total_bytes=$PROGRESS_BYTES" "$PROGRESS_OUT" \
  || fail "settled search did not report a complete bounded scan" "$PROGRESS_OUT"
exec 3>&-
wait "$PROGRESS_PID_LOCAL"
wait "$PROGRESS_TEE_PID"
exec 4<&-

# Retarget Quick View while file A's search worker is parked on a FIFO. The
# new file must render with no old search record or old match after retarget.
RETARGET_ROOT="$WORKDIR/retarget"
mkdir -p "$RETARGET_ROOT"
RETARGET_A="$RETARGET_ROOT/a-source.txt"
RETARGET_B="$RETARGET_ROOT/b-target.txt"
OLD_NEEDLE="OLD_STALE_MARK"
NEW_MARKER="fresh-retarget-body"
printf '%s first\nplain\n%s last\n' "$OLD_NEEDLE" "$OLD_NEEDLE" >"$RETARGET_A"
printf '%s\nnew file only\n' "$NEW_MARKER" >"$RETARGET_B"
RETARGET_A_BODY="$(sed -n '1,20p' "$RETARGET_A")"
RETARGET_OUT="$WORKDIR/retarget.out"
coproc RETARGET_WS {
  "$CLI" workspace --root "$RETARGET_ROOT" \
    --session-store "$WORKDIR/retarget-session.toml" \
    --settings-store "$WORKDIR/retarget-settings.toml" \
    --hotlist-store "$WORKDIR/retarget-hotlist.toml" \
    --connections-store "$WORKDIR/retarget-connections.toml" \
    --fake-credentials --no-auto-reconnect 2>&1
}
RETARGET_PID_LOCAL="$RETARGET_WS_PID"
RETARGET_COPROC_IN="${RETARGET_WS[1]}"
RETARGET_COPROC_OUT="${RETARGET_WS[0]}"
exec 3>&"$RETARGET_COPROC_IN"
exec 4<&"$RETARGET_COPROC_OUT"
exec {RETARGET_COPROC_IN}>&-
exec {RETARGET_COPROC_OUT}<&-
tee "$RETARGET_OUT" <&4 >/dev/null &
RETARGET_TEE_PID=$!
printf 'wait\nexec cursor.to {"index":0}\nexec view.quick_toggle\nquery quick-view\n' >&3
wait_for_text "$RETARGET_OUT" "$OLD_NEEDLE first" 'initial Quick View target'

rm "$RETARGET_A"
mkfifo "$RETARGET_A"
RETARGET_READY="$WORKDIR/retarget-writer-ready"
RETARGET_RELEASE="$WORKDIR/retarget-writer-release"
(
  exec 5>"$RETARGET_A"
  : >"$RETARGET_READY"
  while [ ! -e "$RETARGET_RELEASE" ]; do sleep 0.05; done
) &
RETARGET_WRITER_PID=$!
printf 'exec-nowait view.search {"target":"quick-view","needle":"%s","match_case":true}\n' "$OLD_NEEDLE" >&3
wait_for_file "$RETARGET_READY" 'Quick View FIFO search reader'
rm "$RETARGET_A"
printf '%s\n' "$RETARGET_A_BODY" >"$RETARGET_A"
printf 'query quick-view\n' >&3
wait_for_text "$RETARGET_OUT" 'phase=searching' 'published Quick View search progress'
RETARGET_START="$(( $(wc -c <"$RETARGET_OUT") + 1 ))"
printf 'exec cursor.down\nquery quick-view\n' >&3
wait_for_text "$RETARGET_OUT" "$NEW_MARKER" 'retargeted Quick View content'
tail -c "+$RETARGET_START" "$RETARGET_OUT" >"$WORKDIR/retarget-after.out"
grep -Fq "$NEW_MARKER" "$WORKDIR/retarget-after.out" \
  || fail "retarget did not land file B content" "$RETARGET_OUT"
if grep -Fq 'viewer_search:' "$WORKDIR/retarget-after.out" || \
   grep -Fq 'viewer_match:' "$WORKDIR/retarget-after.out"; then
  fail "retarget exposed stale Quick View search state" "$WORKDIR/retarget-after.out"
fi
: >"$RETARGET_RELEASE"
wait "$RETARGET_WRITER_PID"
exec 3>&-
wait "$RETARGET_PID_LOCAL"
wait "$RETARGET_TEE_PID"
exec 4<&-

# Production settings commands, with a fresh read after each independent key.
SETTINGS="$WORKDIR/settings.toml"
"$CLI" settings --store "$SETTINGS" set viewer.wrap_f3 true >/dev/null
SETTINGS_F3="$WORKDIR/settings-f3.out"
"$CLI" settings --store "$SETTINGS" >"$SETTINGS_F3"
grep -Fq 'viewer.wrap_f3=true' "$SETTINGS_F3" || fail "F3 Wrap did not round-trip" "$SETTINGS_F3"
grep -Fq 'viewer.wrap_quick_view=false' "$SETTINGS_F3" \
  || fail "F3 Wrap write changed the Quick View sibling" "$SETTINGS_F3"
"$CLI" settings --store "$SETTINGS" set viewer.wrap_quick_view true >/dev/null
"$CLI" settings --store "$SETTINGS" set viewer.wrap_quick_view false >/dev/null
SETTINGS_QV="$WORKDIR/settings-qv.out"
"$CLI" settings --store "$SETTINGS" >"$SETTINGS_QV"
grep -Fq 'viewer.wrap_f3=true' "$SETTINGS_QV" \
  || fail "Quick View Wrap write changed the F3 sibling" "$SETTINGS_QV"
grep -Fq 'viewer.wrap_quick_view=false' "$SETTINGS_QV" \
  || fail "Quick View Wrap did not round-trip independently" "$SETTINGS_QV"

echo VIEWER_SEARCH_E2E_OK
