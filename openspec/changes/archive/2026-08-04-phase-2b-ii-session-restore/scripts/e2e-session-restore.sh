#!/usr/bin/env bash
# Product loop: phase-2b-ii-session-restore — mutate workspace state against an
# injectable session.toml, flush, reopen, assert domain restore, print
# SESSION_RESTORE_OK. Must fail if restore is a no-op (fresh defaults).
set -euo pipefail

REPO_ROOT="$(git -C "$(dirname "${BASH_SOURCE[0]}")" rev-parse --show-toplevel)"
cd "$REPO_ROOT"
test -f Cargo.toml

cargo build -p helm-cli
TARGET_DIR="${CARGO_TARGET_DIR:-${REPO_ROOT}/target}"
CLI="${TARGET_DIR}/debug/helm-cli"
test -x "$CLI"

WORKDIR="${REPO_ROOT}/target/e2e-session-restore"
rm -rf "$WORKDIR"
mkdir -p "$WORKDIR/pane-a" "$WORKDIR/pane-b" "$WORKDIR/pane-c"
printf 'a' >"$WORKDIR/pane-a/a.txt"
printf 'b' >"$WORKDIR/pane-b/b.txt"
printf 'e' >"$WORKDIR/pane-b/extra.txt"
printf 'c' >"$WORKDIR/pane-c/c.txt"

SESSION_STORE="$WORKDIR/session.toml"
# VPath display form on Unix == realpath absolute path.
PANE_A="$(realpath "$WORKDIR/pane-a")"
PANE_B="$(realpath "$WORKDIR/pane-b")"
PANE_C="$(realpath "$WORKDIR/pane-c")"
ROOT="$(realpath "$WORKDIR")"

# Listing order under WORKDIR is alphabetical: pane-a=0, pane-b=1, pane-c=2.
# Mutate: left gets two tabs (pane-a, pane-b) with selection/cursor/history on
# the pane-b tab; right enters pane-c; active side = right.
MUTATE_SCRIPT="$WORKDIR/mutate.txt"
{
  echo 'exec cursor.to {"index":0}'
  echo 'exec nav.enter'
  echo 'exec tab.new'
  echo 'exec nav.parent'
  echo 'exec cursor.to {"index":1}'
  echo 'exec nav.enter'
  echo 'exec select.pattern {"pattern":"*.txt"}'
  echo 'exec cursor.to {"index":0}'
  echo 'exec panel.switch'
  echo 'exec cursor.to {"index":2}'
  echo 'exec nav.enter'
  echo 'query session'
  echo 'flush-session'
} >"$MUTATE_SCRIPT"

BEFORE="$WORKDIR/before.out"
"$CLI" workspace --root "$ROOT" --session-store "$SESSION_STORE" \
  <"$MUTATE_SCRIPT" >"$BEFORE" 2>"$WORKDIR/mutate.err" || {
  echo "mutate/flush session failed:" >&2
  cat "$WORKDIR/mutate.err" >&2
  cat "$BEFORE" >&2
  exit 1
}

test -f "$SESSION_STORE" || {
  echo "flush-session did not create $SESSION_STORE" >&2
  exit 1
}

# Capture domain lines from the pre-close query (ignore any non-session noise).
BEFORE_SESSION="$WORKDIR/before.session"
rg '^session:' "$BEFORE" >"$BEFORE_SESSION" || {
  echo "mutate phase produced no session: lines" >&2
  cat "$BEFORE" >&2
  exit 1
}

# Guards that must fire against a no-op restore (fresh dual-pane on ROOT).
rg -q "session: active_side=right" "$BEFORE_SESSION"
rg -q "session: left active_tab=" "$BEFORE_SESSION"
rg -F "path=$PANE_A" "$BEFORE_SESSION"
rg -F "path=$PANE_B" "$BEFORE_SESSION"
rg -F "path=$PANE_C" "$BEFORE_SESSION"
# pane-b tab must carry selection + cursor + history (not empty defaults).
rg -F "path=$PANE_B" "$BEFORE_SESSION" | rg -q 'selected=.+\.txt'
rg -F "path=$PANE_B" "$BEFORE_SESSION" | rg -q 'cursor=.+\.txt'
rg -q "history_back=$ROOT" "$BEFORE_SESSION" \
  || rg -q "history_back=$PANE_A" "$BEFORE_SESSION" \
  || {
    echo "expected non-empty history_back mentioning root or pane-a:" >&2
    cat "$BEFORE_SESSION" >&2
    exit 1
  }

REOPEN_SCRIPT="$WORKDIR/reopen.txt"
echo 'query session' >"$REOPEN_SCRIPT"
AFTER="$WORKDIR/after.out"
"$CLI" workspace --root "$ROOT" --session-store "$SESSION_STORE" \
  <"$REOPEN_SCRIPT" >"$AFTER" 2>"$WORKDIR/reopen.err" || {
  echo "reopen/query session failed:" >&2
  cat "$WORKDIR/reopen.err" >&2
  cat "$AFTER" >&2
  exit 1
}

AFTER_SESSION="$WORKDIR/after.session"
rg '^session:' "$AFTER" >"$AFTER_SESSION" || {
  echo "reopen produced no session: lines" >&2
  cat "$AFTER" >&2
  exit 1
}

# Domain equality: restored snapshot must match the flushed pre-close query.
# (Whitespace-stable format_session lines.)
if ! cmp -s "$BEFORE_SESSION" "$AFTER_SESSION"; then
  echo "session restore mismatch (restore looks like a no-op or partial):" >&2
  echo "--- before ---" >&2
  cat "$BEFORE_SESSION" >&2
  echo "--- after ---" >&2
  cat "$AFTER_SESSION" >&2
  diff -u "$BEFORE_SESSION" "$AFTER_SESSION" >&2 || true
  exit 1
fi

# Explicit anti-no-op: must not be both panes only on ROOT with active left.
if rg -q "session: active_side=left" "$AFTER_SESSION" \
  && ! rg -F "path=$PANE_B" "$AFTER_SESSION"; then
  echo "restore collapsed to defaults despite flushed snapshot" >&2
  exit 1
fi

echo SESSION_RESTORE_OK
