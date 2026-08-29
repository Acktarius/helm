#!/usr/bin/env bash
set -euo pipefail

script_dir="$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)"
repo_root="$(git -C "$script_dir" rev-parse --show-toplevel)"
cd "$repo_root"

# These integration cases drive the shipped CLI queue boundary and assert the
# filesystem result for every supported inverse and refusal class.
cargo test -p helm-cli --test undo

echo GLOBAL_UNDO_CLI_OK
