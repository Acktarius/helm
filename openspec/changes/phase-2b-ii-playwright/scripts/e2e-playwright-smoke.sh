#!/usr/bin/env bash
# Product-loop entry for phase-2b-ii-playwright (thin Playwright smoke).
# Full forge e2e wiring lands in task 5.1; this script already runs the real smoke.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/../../../.." && pwd)"
FRONTEND="$ROOT/apps/helm-desktop/frontend"

if [[ -z "${DISPLAY:-}" ]] && ! command -v xvfb-run >/dev/null 2>&1; then
  echo "e2e-playwright-smoke: DISPLAY unset and xvfb-run not found" >&2
  exit 1
fi

if [[ ! -x "$ROOT/target/release/helm-desktop" ]]; then
  echo "e2e-playwright-smoke: missing release binary — build with:" >&2
  echo "  cargo build -p helm-desktop --features e2e-testing --release" >&2
  exit 1
fi

if [[ ! -f "$FRONTEND/dist/index.html" ]] || grep -q 'helm-frontend-not-built' "$FRONTEND/dist/index.html"; then
  echo "e2e-playwright-smoke: frontend not built — run:" >&2
  echo "  cd apps/helm-desktop/frontend && npm ci && npm run build" >&2
  exit 1
fi

cd "$FRONTEND"
if command -v xvfb-run >/dev/null 2>&1 && [[ -z "${DISPLAY:-}" || "${HELM_E2E_FORCE_XVFB:-}" == "1" ]]; then
  xvfb-run -a npm run test:e2e
else
  npm run test:e2e
fi

echo "PLAYWRIGHT_SMOKE_OK"
