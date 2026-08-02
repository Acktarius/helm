#!/usr/bin/env bash
# Product loop: helm-cli edit → OsEditorLauncher → stub EDITOR records argv.
# Offline (local disk only). Asserts stub received the fixture OS path, plus
# missing-editor (and directory refuse) non-zero exits.
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../../../../.." && pwd)"
cd "$REPO_ROOT"
test -f Cargo.toml

cargo build -p helm-cli
TARGET_DIR="${CARGO_TARGET_DIR:-${REPO_ROOT}/target}"
CLI="${TARGET_DIR}/debug/helm-cli"
test -x "$CLI"

WORKDIR="${REPO_ROOT}/target/e2e-external-editor"
rm -rf "$WORKDIR"
mkdir -p "$WORKDIR"

NOTES="${WORKDIR}/notes.txt"
printf 'alpha\nbeta\n' >"$NOTES"

ARGV_LOG="${WORKDIR}/editor-argv.txt"
STUB="${WORKDIR}/fake-editor.sh"
cat >"$STUB" <<EOF
#!/bin/sh
printf '%s\n' "\$@" >>'${ARGV_LOG}'
EOF
chmod +x "$STUB"

# Prefer EDITOR for this loop; leave VISUAL unset so resolution is unambiguous.
unset VISUAL || true
export EDITOR="$STUB"

# --- edit launches stub with fixture OS path ---
"$CLI" edit "$NOTES"

# Detached spawn: poll briefly until the stub has written argv.
EXPECTED="$(realpath "$NOTES")"
found=0
for _ in $(seq 1 100); do
  if [[ -s "$ARGV_LOG" ]] && rg -F -q "$EXPECTED" "$ARGV_LOG"; then
    found=1
    break
  fi
  sleep 0.05
done
if [[ "$found" -ne 1 ]]; then
  echo "stub editor argv missing expected path $EXPECTED" >&2
  echo "--- argv log ---" >&2
  cat "$ARGV_LOG" 2>/dev/null || echo "(empty/missing)" >&2
  exit 1
fi

# --- workspace exec file.edit ---
rm -f "$ARGV_LOG"
SCRIPT_WS="${WORKDIR}/ws-edit.txt"
printf 'exec file.edit {"path":"%s"}\n' "$EXPECTED" >"$SCRIPT_WS"
"$CLI" workspace --root "$WORKDIR" <"$SCRIPT_WS" >/dev/null
found=0
for _ in $(seq 1 100); do
  if [[ -s "$ARGV_LOG" ]] && rg -F -q "$EXPECTED" "$ARGV_LOG"; then
    found=1
    break
  fi
  sleep 0.05
done
if [[ "$found" -ne 1 ]]; then
  echo "workspace file.edit stub argv missing expected path $EXPECTED" >&2
  cat "$ARGV_LOG" 2>/dev/null || echo "(empty/missing)" >&2
  exit 1
fi

# --- missing editor ---
unset EDITOR VISUAL || true
set +e
MISSING_ERR="${WORKDIR}/missing.err"
"$CLI" edit "$NOTES" >/dev/null 2>"$MISSING_ERR"
missing_rc=$?
set -e
if [[ "$missing_rc" -eq 0 ]]; then
  echo "edit with no EDITOR/VISUAL must exit non-zero" >&2
  exit 1
fi
if ! rg -qi 'EditorNotConfigured|VISUAL|EDITOR' "$MISSING_ERR"; then
  echo "missing-editor stderr not actionable:" >&2
  cat "$MISSING_ERR" >&2
  exit 1
fi

# --- directory refuse ---
SUBDIR="${WORKDIR}/subdir"
mkdir -p "$SUBDIR"
printf 'x\n' >"${SUBDIR}/x.txt"
export EDITOR="$STUB"
unset VISUAL || true
rm -f "$ARGV_LOG"
set +e
DIR_ERR="${WORKDIR}/dir.err"
"$CLI" edit "$SUBDIR" >/dev/null 2>"$DIR_ERR"
dir_rc=$?
set -e
if [[ "$dir_rc" -eq 0 ]]; then
  echo "edit of directory must exit non-zero" >&2
  exit 1
fi
if ! rg -qi 'dir|IsADirectory|directory' "$DIR_ERR"; then
  echo "directory-refuse stderr not actionable:" >&2
  cat "$DIR_ERR" >&2
  exit 1
fi
if [[ -s "$ARGV_LOG" ]]; then
  echo "directory refuse must not spawn stub editor; argv log:" >&2
  cat "$ARGV_LOG" >&2
  exit 1
fi

echo EXTERNAL_EDITOR_E2E_OK
