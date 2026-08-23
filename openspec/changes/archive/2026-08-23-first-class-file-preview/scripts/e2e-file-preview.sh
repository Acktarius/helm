#!/usr/bin/env bash
# Product loop: first-class-file-preview — core + CLI leg, driven through the
# REAL compiled `helm-cli` binary as separate process invocations:
#
#   open the viewer on a real file -> read a frontier window (exact extent,
#   exhaustion, absolute byte position) -> enable quick view -> read the
#   quick-view window -> flush the session -> RESTART (a separate process)
#   -> the enablement is restored AND the quick-view session re-arms without
#   any listing-order luck (review F2's product proof).
#
# The desktop leg (virtualized deep scroll, syntax spans, wrap, wheel,
# restart handoff through the packaged WebKit webview) is the companion
# Playwright step in e2e.json.
#
# Isolation: the session store lives under a temp WORKDIR; nothing reads or
# writes the developer's real state.
set -euo pipefail

REPO_ROOT="$(git -C "$(dirname "${BASH_SOURCE[0]}")" rev-parse --show-toplevel)"
cd "$REPO_ROOT"
test -f Cargo.toml

cargo build -p helm-cli
TARGET_DIR="${CARGO_TARGET_DIR:-${REPO_ROOT}/target}"
CLI="${TARGET_DIR}/debug/helm-cli"
test -x "$CLI"

WORKDIR="${REPO_ROOT}/target/e2e-file-preview"
rm -rf "$WORKDIR"
mkdir -p "$WORKDIR/root"
SESSION="$WORKDIR/session.toml"

# 99 lines l0..l98: l0..l9 are 3 bytes each ("lN\n"), l10..l98 are 4 bytes.
for i in $(seq 0 98); do echo "l$i"; done > "$WORKDIR/root/n99.txt"

fail() {
  echo "FILE_PREVIEW_E2E FAILED: $1" >&2
  if [ -n "${2:-}" ] && [ -f "${2:-}" ]; then
    echo "--- output ---" >&2
    cat "$2" >&2
  fi
  exit 1
}

OUT1="$WORKDIR/run1.out"
"$CLI" workspace --root "$WORKDIR/root" --session-store "$SESSION" > "$OUT1" <<'EOF'
wait
exec cursor.down
exec view.open
exec view.goto {"offset":60}
query view
exec view.quick_toggle
query quick-view
query session
flush-session
EOF

# Frontier window: exact extent, exhaustion, and the absolute byte position
# of line 60 (10 three-byte lines + 50 four-byte lines = 230).
grep -q "L0061: l60" "$OUT1" || fail "viewer window must start at line 61" "$OUT1"
grep -q "L0099: l98" "$OUT1" || fail "viewer window must reach the last line" "$OUT1"
grep -q "indexed_lines=99 exhausted=true first_byte=230" "$OUT1" \
  || fail "frontier meta must report exact extent, exhaustion, byte position" "$OUT1"
# Quick view enabled and answering.
grep -q "session: quick_view=true" "$OUT1" || fail "toggle must enable quick view in core" "$OUT1"
grep -q "L0001: l0" "$OUT1" || fail "quick-view window must render the cursor file" "$OUT1"
# Enablement persisted to the session store.
grep -q "quick_view_enabled = true" "$SESSION" \
  || fail "session store must persist quick-view enablement" "$SESSION"

# RESTART: a separate process over the same session store. The enablement
# must be restored, and `query quick-view` must answer — the F2 heal: the
# quick-view session re-arms on demand, not by listing-order luck.
OUT2="$WORKDIR/run2.out"
"$CLI" workspace --root "$WORKDIR/root" --session-store "$SESSION" > "$OUT2" <<'EOF'
wait
query session
query quick-view
EOF

grep -q "session: quick_view=true" "$OUT2" || fail "restart must restore quick-view enablement" "$OUT2"
grep -q "L0001: l0" "$OUT2" || fail "restarted quick view must re-arm and answer" "$OUT2"

echo "FILE_PREVIEW_E2E_OK"
