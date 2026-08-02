#!/usr/bin/env bash
# Product loop: workspace multi-rename apply → assert → undo → originals,
# plus one-shot `helm-cli multi-rename`. Offline (local disk only).
# Asserts domain side effects (filesystem names + content), not mere exit 0.
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../../../../.." && pwd)"
cd "$REPO_ROOT"
test -f Cargo.toml

cargo build -p helm-cli
TARGET_DIR="${CARGO_TARGET_DIR:-${REPO_ROOT}/target}"
CLI="${TARGET_DIR}/debug/helm-cli"
test -x "$CLI"

WORKDIR="${REPO_ROOT}/target/e2e-multi-rename"
rm -rf "$WORKDIR"
mkdir -p "$WORKDIR"

printf 'alpha-body\n' >"$WORKDIR/alpha.txt"
printf 'beta-body\n' >"$WORKDIR/beta.txt"

# --- workspace: select → apply → assert → undo → originals ---
SCRIPT_WS="${WORKDIR}/ws-apply-undo.txt"
{
  echo 'exec select.pattern {"pattern":"*.txt"}'
  echo 'exec file.multi_rename.apply {"search":".txt","replace":"-[C].txt","counter_start":1,"counter_width":1}'
} >"$SCRIPT_WS"
WS_OUT="${WORKDIR}/ws-apply.out"
"$CLI" workspace --root "$WORKDIR" <"$SCRIPT_WS" >"$WS_OUT" 2>&1 || {
  echo "workspace multi-rename apply failed:" >&2
  cat "$WS_OUT" >&2
  exit 1
}

test -f "$WORKDIR/alpha-1.txt"
test -f "$WORKDIR/beta-2.txt"
test ! -e "$WORKDIR/alpha.txt"
test ! -e "$WORKDIR/beta.txt"
rg -q 'alpha-body' "$WORKDIR/alpha-1.txt"
rg -q 'beta-body' "$WORKDIR/beta-2.txt"

# Fresh tree for the combined apply+undo session (undo slot is in-process).
rm -rf "$WORKDIR"
mkdir -p "$WORKDIR"
printf 'alpha-body\n' >"$WORKDIR/alpha.txt"
printf 'beta-body\n' >"$WORKDIR/beta.txt"

SCRIPT_UNDO="${WORKDIR}/ws-undo.txt"
{
  echo 'exec select.pattern {"pattern":"*.txt"}'
  echo 'exec file.multi_rename.apply {"search":".txt","replace":"-[C].txt","counter_start":1,"counter_width":1}'
  echo 'exec file.multi_rename.undo'
} >"$SCRIPT_UNDO"

UNDO_OUT="${WORKDIR}/ws-undo.out"
"$CLI" workspace --root "$WORKDIR" <"$SCRIPT_UNDO" >"$UNDO_OUT" 2>&1 || {
  echo "workspace multi-rename apply+undo failed:" >&2
  cat "$UNDO_OUT" >&2
  exit 1
}

test -f "$WORKDIR/alpha.txt"
test -f "$WORKDIR/beta.txt"
test ! -e "$WORKDIR/alpha-1.txt"
test ! -e "$WORKDIR/beta-2.txt"
rg -q 'alpha-body' "$WORKDIR/alpha.txt"
rg -q 'beta-body' "$WORKDIR/beta.txt"

# --- one-shot helm-cli multi-rename ---
rm -rf "$WORKDIR"
mkdir -p "$WORKDIR"
printf 'alpha-body\n' >"$WORKDIR/alpha.txt"
printf 'beta-body\n' >"$WORKDIR/beta.txt"

ONESHOT_OUT="${WORKDIR}/oneshot.out"
"$CLI" multi-rename \
  --search=.txt \
  --replace=-[C].txt \
  --counter-start=1 \
  --counter-width=1 \
  "$WORKDIR/alpha.txt" \
  "$WORKDIR/beta.txt" \
  >"$ONESHOT_OUT" 2>&1 || {
  echo "one-shot multi-rename failed:" >&2
  cat "$ONESHOT_OUT" >&2
  exit 1
}

test -f "$WORKDIR/alpha-1.txt"
test -f "$WORKDIR/beta-2.txt"
test ! -e "$WORKDIR/alpha.txt"
test ! -e "$WORKDIR/beta.txt"
rg -q 'alpha-body' "$WORKDIR/alpha-1.txt"
rg -q 'beta-body' "$WORKDIR/beta-2.txt"
rg -q 'alpha-1\.txt' "$ONESHOT_OUT"
rg -q 'beta-2\.txt' "$ONESHOT_OUT"

echo MULTI_RENAME_E2E_OK
