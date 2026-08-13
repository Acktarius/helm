#!/usr/bin/env bash
set -euo pipefail

script_dir="$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)"
repo_root="$(CDPATH= cd -- "$script_dir/../../../.." && pwd)"
cd "$repo_root"

if [[ "${1:-}" != "--self-test" && "${1:-}" != "--probe" ]]; then
  cargo test -p helm-tui --lib \
    app::tests::full_view_close_dispatches_core_and_exclusively_owns_input -- --exact
fi

exec python3 "$script_dir/e2e_tui_viewer.py" "$@"
