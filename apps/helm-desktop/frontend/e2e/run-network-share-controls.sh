#!/usr/bin/env bash
set -euo pipefail
repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../../../.." && pwd)"
if [[ -e /tmp/helm-playwright.sock ]]; then
  echo 'An existing Helm Playwright socket is present; refusing to replace another app connection.' >&2
  exit 1
fi
export CARGO_INCREMENTAL=0
export HELM_DESKTOP_BIN="${HELM_DESKTOP_BIN:-$repo_root/target/release/helm-desktop}"
cd "$repo_root/apps/helm-desktop/frontend"
npx playwright test -c e2e/playwright.config.ts network-share-controls.spec.ts network-location-identity.spec.ts networking-assisted-mount.spec.ts
