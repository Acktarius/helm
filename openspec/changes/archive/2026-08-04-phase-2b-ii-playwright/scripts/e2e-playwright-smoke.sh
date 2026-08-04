#!/usr/bin/env bash
# Product-loop entry for phase-2b-ii-playwright (thin Playwright smoke).
# Self-contained from repo root: build frontend + e2e-featured release binary
# when missing, ensure Playwright Chromium for the runner host, then smoke.
# Fail closed — never print PLAYWRIGHT_SMOKE_OK unless the smoke exits 0.
set -euo pipefail

ROOT="$(git -C "$(dirname "${BASH_SOURCE[0]}")" rev-parse --show-toplevel)"
cd "$ROOT"
test -f Cargo.toml

FRONTEND="$ROOT/apps/helm-desktop/frontend"
DESKTOP="${CARGO_TARGET_DIR:-$ROOT/target}/release/helm-desktop"
NEED_BINARY_REBUILD=0

if [[ -z "${DISPLAY:-}" ]] && ! command -v xvfb-run >/dev/null 2>&1; then
  echo "e2e-playwright-smoke: DISPLAY unset and xvfb-run not found" >&2
  exit 1
fi

# -- frontend deps + assets ---------------------------------------------
pushd "$FRONTEND" >/dev/null
test -d node_modules || npm ci

if [[ ! -f dist/index.html ]] || grep -q 'helm-frontend-not-built' dist/index.html; then
  echo "e2e-playwright-smoke: building frontend dist…" >&2
  npm run build
  NEED_BINARY_REBUILD=1
fi
if [[ ! -f dist/index.html ]] || grep -q 'helm-frontend-not-built' dist/index.html; then
  echo "e2e-playwright-smoke: frontend dist still missing/placeholder after build" >&2
  exit 1
fi

# Chromium hosts the Playwright test runner only; assertions hit the native
# webview via /tmp/helm-playwright.sock (same as CI).
npx playwright install chromium
popd >/dev/null

# -- e2e-featured release binary (embeds frontend/dist) -----------------
if [[ ! -x "$DESKTOP" || "$NEED_BINARY_REBUILD" -eq 1 ]]; then
  echo "e2e-playwright-smoke: building helm-desktop --features e2e-testing --release…" >&2
  cargo build -p helm-desktop --features e2e-testing --release
fi
if [[ ! -x "$DESKTOP" ]]; then
  echo "e2e-playwright-smoke: missing release binary at $DESKTOP" >&2
  exit 1
fi

# -- smoke --------------------------------------------------------------
cd "$FRONTEND"
export LIBGL_ALWAYS_SOFTWARE="${LIBGL_ALWAYS_SOFTWARE:-1}"
export GALLIUM_DRIVER="${GALLIUM_DRIVER:-llvmpipe}"

if command -v xvfb-run >/dev/null 2>&1 && [[ -z "${DISPLAY:-}" || "${HELM_E2E_FORCE_XVFB:-}" == "1" ]]; then
  xvfb-run -a npm run test:e2e
else
  npm run test:e2e
fi

echo "PLAYWRIGHT_SMOKE_OK"
