#!/usr/bin/env bash
set -euo pipefail

script_dir="$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)"
repo_root="$(CDPATH= cd -- "$script_dir/../../../.." && pwd)"
cd "$repo_root"

if [[ "${1:-}" != "--self-test" ]]; then
  cargo build --release -p helm-cli
fi

exec python3 "$script_dir/e2e_tui_connections.py" "$@"
