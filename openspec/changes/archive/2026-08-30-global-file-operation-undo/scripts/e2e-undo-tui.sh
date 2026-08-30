#!/usr/bin/env bash
set -euo pipefail

script_dir="$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)"
repo_root="$(git -C "$script_dir" rev-parse --show-toplevel)"
cd "$repo_root"

# The focused terminal integration cases send a real Ctrl+Z key event through
# core resolution and assert queue status plus filesystem preservation.
cargo test -p helm-tui ctrl_z

echo GLOBAL_UNDO_TUI_OK
