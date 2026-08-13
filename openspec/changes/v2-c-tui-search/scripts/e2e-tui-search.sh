#!/usr/bin/env bash
set -euo pipefail

script_dir="$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)"
repo_root="$(CDPATH= cd -- "$script_dir/../../../.." && pwd)"
cd "$repo_root"

if [[ "${1:-}" != "--self-test" && "${1:-}" != "--probe" ]]; then
  cargo test -p helm-tui --lib \
    app::tests::search_escape_cancels_core_or_retains_ownership_on_failure_and_blocks_other_modes -- --exact
fi

exec python3 "$script_dir/e2e_tui_search.py" "$@"
