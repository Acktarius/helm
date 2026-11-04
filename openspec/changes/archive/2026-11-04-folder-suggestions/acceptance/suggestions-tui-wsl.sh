#!/usr/bin/env bash
# Task 10.1 Linux PTY loop, run from Windows through WSL:
#   MSYS_NO_PATHCONV=1 wsl.exe -e bash /mnt/s/Projects/helm/openspec/changes/archive/2026-11-04-folder-suggestions/acceptance/suggestions-tui-wsl.sh
# Builds the current source as a Linux helm-tui (target dir on the Linux
# filesystem, never the shared Windows target) and runs suggestions-tui.py.
# Needs Python 3.11+ for tomllib; HELM_PTY_PYTHON overrides the interpreter.
set -euo pipefail
[ -f "$HOME/.cargo/env" ] && source "$HOME/.cargo/env"
REPO="$(cd "$(dirname "${BASH_SOURCE[0]}")/../../../../.." && pwd)"
export CARGO_TARGET_DIR="${HELM_PTY_TARGET_DIR:-$HOME/helm-target-fs}"
export CARGO_PROFILE_DEV_DEBUG=line-tables-only CARGO_INCREMENTAL=0
PY="${HELM_PTY_PYTHON:-}"
if [ -z "$PY" ]; then
  for candidate in python3.13 python3.12 python3.11 \
      "$HOME"/.local/share/uv/python/cpython-3.1[1-9]*-linux-*/bin/python3.1[1-9]; do
    if command -v "$candidate" >/dev/null 2>&1 \
        && "$candidate" -c 'import sys; sys.exit(sys.version_info < (3, 11))'; then
      PY="$candidate"; break
    fi
  done
fi
[ -n "$PY" ] || { echo "suggestions-tui-wsl: no Python 3.11+ found (set HELM_PTY_PYTHON)" >&2; exit 2; }
cd "$REPO"
cargo build -p helm-tui 2>&1 | tail -3
"$PY" openspec/changes/archive/2026-11-04-folder-suggestions/acceptance/suggestions-tui.py \
  --binary "$CARGO_TARGET_DIR/debug/helm-tui" \
  --output "$REPO/design/workspace-refresh/evidence/folder-suggestions/tui-pty"
