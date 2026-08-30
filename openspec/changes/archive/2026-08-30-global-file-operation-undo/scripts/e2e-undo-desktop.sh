#!/usr/bin/env bash
set -euo pipefail

script_dir="$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)"
repo_root="$(git -C "$script_dir" rev-parse --show-toplevel)"
frontend="$repo_root/apps/helm-desktop/frontend"

cd "$frontend"
npm run build

cd "$repo_root"
cargo build -p helm-desktop --features e2e-testing --release

target_dir="${CARGO_TARGET_DIR:-$repo_root/target}"
if [[ "$target_dir" != /* ]]; then
  target_dir="$repo_root/$target_dir"
fi
desktop="$target_dir/release/helm-desktop"
test -x "$desktop"

cd "$frontend"
HELM_DESKTOP_BIN="$desktop" \
  npx playwright test -c e2e/playwright.config.ts e2e/global-undo.spec.ts

echo GLOBAL_UNDO_DESKTOP_OK
