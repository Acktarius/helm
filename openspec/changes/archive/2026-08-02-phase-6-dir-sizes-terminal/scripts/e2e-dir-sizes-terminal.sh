#!/usr/bin/env bash
# Product loop: dir-size (select.toggle_size → query window) + terminal
# (HELM_TERMINAL stub records cwd) + non-local refuse via FakeVfs hang-list.
# Offline (local disk + in-memory FakeVfs). Prints DIR_SIZES_TERMINAL_E2E_OK.
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../../../.." && pwd)"
cd "$REPO_ROOT"
test -f Cargo.toml

cargo build -p helm-cli
TARGET_DIR="${CARGO_TARGET_DIR:-${REPO_ROOT}/target}"
CLI="${TARGET_DIR}/debug/helm-cli"
test -x "$CLI"

WORKDIR="${REPO_ROOT}/target/e2e-dir-sizes-terminal"
rm -rf "$WORKDIR"
mkdir -p "$WORKDIR"

# --- fixture: nested dir with known file lengths (expected = sum) ---
NESTED="${WORKDIR}/nested"
mkdir -p "${NESTED}/deep"
# Distinct lengths so a wrong walk cannot accidentally equal the full total.
python3 - "$WORKDIR" <<'PY'
import sys
from pathlib import Path
root = Path(sys.argv[1])
(root / "nested" / "a.bin").write_bytes(b"\0" * 100)
(root / "nested" / "deep" / "b.bin").write_bytes(b"\0" * 50)
(root / "sibling.txt").write_bytes(b"\0" * 7)
PY
EXPECTED_NESTED=$((100 + 50))

# --- dir-size: toggle_size lands size in query window ---
SCRIPT_SIZE="${WORKDIR}/ws-size.txt"
cat >"$SCRIPT_SIZE" <<'EOF'
exec cursor.first
exec select.toggle_size
query window left
EOF
SIZE_OUT="${WORKDIR}/size.out"
"$CLI" workspace --root "$WORKDIR" <"$SCRIPT_SIZE" >"$SIZE_OUT"

NESTED_LINE="$(rg -F $'nested\t' "$SIZE_OUT" || true)"
if [[ -z "$NESTED_LINE" ]]; then
  echo "query window missing nested row:" >&2
  cat "$SIZE_OUT" >&2
  exit 1
fi
NESTED_SIZE="$(printf '%s\n' "$NESTED_LINE" | awk -F'\t' '{print $2}')"
if [[ "$NESTED_SIZE" != "$EXPECTED_NESTED" ]]; then
  echo "nested size want $EXPECTED_NESTED got $NESTED_SIZE; window:" >&2
  cat "$SIZE_OUT" >&2
  exit 1
fi
# Discriminator: sibling must not equal nested total
SIB_LINE="$(rg -F $'sibling.txt\t' "$SIZE_OUT" || true)"
SIB_SIZE="$(printf '%s\n' "$SIB_LINE" | awk -F'\t' '{print $2}')"
if [[ "$SIB_SIZE" == "$EXPECTED_NESTED" ]]; then
  echo "sibling size must differ from nested total" >&2
  exit 1
fi

# --- terminal stub records cwd ---
CWD_LOG="${WORKDIR}/terminal-cwd.txt"
STUB="${WORKDIR}/fake-terminal.sh"
cat >"$STUB" <<EOF
#!/bin/sh
printf '%s\n' "\$(pwd)" >>'${CWD_LOG}'
EOF
chmod +x "$STUB"
export HELM_TERMINAL="$STUB"

PANE="${WORKDIR}/pane"
mkdir -p "$PANE"
rm -f "$CWD_LOG"
"$CLI" terminal "$PANE"

EXPECTED_PANE="$(realpath "$PANE")"
found=0
for _ in $(seq 1 100); do
  if [[ -s "$CWD_LOG" ]] && rg -F -q "$EXPECTED_PANE" "$CWD_LOG"; then
    found=1
    break
  fi
  sleep 0.05
done
if [[ "$found" -ne 1 ]]; then
  echo "stub terminal cwd missing expected path $EXPECTED_PANE" >&2
  echo "--- cwd log ---" >&2
  cat "$CWD_LOG" 2>/dev/null || echo "(empty/missing)" >&2
  exit 1
fi

# --- workspace exec shell.open_terminal ---
rm -f "$CWD_LOG"
SCRIPT_TERM="${WORKDIR}/ws-term.txt"
printf 'exec shell.open_terminal\n' >"$SCRIPT_TERM"
"$CLI" workspace --root "$PANE" <"$SCRIPT_TERM" >/dev/null
found=0
for _ in $(seq 1 100); do
  if [[ -s "$CWD_LOG" ]] && rg -F -q "$EXPECTED_PANE" "$CWD_LOG"; then
    found=1
    break
  fi
  sleep 0.05
done
if [[ "$found" -ne 1 ]]; then
  echo "workspace shell.open_terminal stub cwd missing $EXPECTED_PANE" >&2
  cat "$CWD_LOG" 2>/dev/null || echo "(empty/missing)" >&2
  exit 1
fi

# --- non-local refuse (FakeVfs via --hang-list): no spawn ---
rm -f "$CWD_LOG"
set +e
REFUSE_ERR="${WORKDIR}/refuse.err"
printf 'exec shell.open_terminal\n' | "$CLI" workspace --root . --hang-list docs >/dev/null 2>"$REFUSE_ERR"
refuse_rc=$?
set -e
if [[ "$refuse_rc" -eq 0 ]]; then
  echo "FakeVfs shell.open_terminal must exit non-zero" >&2
  exit 1
fi
if ! rg -qi 'TerminalPathUnsupported|local|no local OS path' "$REFUSE_ERR"; then
  echo "non-local refuse stderr not actionable:" >&2
  cat "$REFUSE_ERR" >&2
  exit 1
fi
if [[ -s "$CWD_LOG" ]]; then
  echo "non-local refuse must not spawn stub; cwd log:" >&2
  cat "$CWD_LOG" >&2
  exit 1
fi

echo DIR_SIZES_TERMINAL_E2E_OK
