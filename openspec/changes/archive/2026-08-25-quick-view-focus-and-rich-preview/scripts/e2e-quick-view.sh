#!/usr/bin/env bash
# Product loop: quick-view-focus-and-rich-preview — desktop webview leg.
#
# Rebuilds the frontend dist (fast/incremental via vite — always run so a
# stale dist can never mask a regression), then ensures an e2e-testing
# desktop binary exists (building one only if it is missing), and drives
# the packaged WebKitGTK webview through the new focused-quick-view /
# document-card Playwright spec (`e2e/quick-view-focus.spec.ts`) — real
# click-to-focus, real PageDown scrolling, real Esc/Tab exit, and a real
# `.pdf` cursor target's document card, all against the actual product.
#
# This step alone would fail against a stubbed command handler: it asserts
# on rendered DOM after real IPC round trips (Query::QuickView content,
# `document_kind`, `file.open_system` dispatch), not on any local fixture
# alone.
#
# The core/CLI leg (document-kind detection, file.open_system dispatch,
# expanded syntax spans) is proven separately by the `core-viewer-suites`
# step in this change's e2e.json.
set -euo pipefail

REPO_ROOT="$(git -C "$(dirname "${BASH_SOURCE[0]}")" rev-parse --show-toplevel)"
cd "$REPO_ROOT"
test -f Cargo.toml

fail() {
  echo "QUICK_VIEW_FOCUS_E2E FAILED: $1" >&2
  exit 1
}

FRONTEND_DIR="$REPO_ROOT/apps/helm-desktop/frontend"
[ -d "$FRONTEND_DIR" ] || fail "frontend directory missing: $FRONTEND_DIR"

echo "== rebuilding the frontend dist =="
(cd "$FRONTEND_DIR" && npm run build) || fail "frontend build failed"

BINARY="$REPO_ROOT/target/release/helm-desktop"
if [ ! -x "$BINARY" ]; then
  echo "== building the e2e-testing desktop binary (missing) =="
  cargo build -p helm-desktop --features e2e-testing --release \
    || fail "desktop e2e-testing binary build failed"
fi
test -x "$BINARY" || fail "helm-desktop binary missing after build: $BINARY"

export HELM_DESKTOP_BIN="$BINARY"

echo "== running e2e/quick-view-focus.spec.ts against the real webview =="
(cd "$FRONTEND_DIR" && npm run test:e2e -- e2e/quick-view-focus.spec.ts) \
  || fail "quick-view-focus.spec.ts failed"

echo "QUICK_VIEW_FOCUS_E2E_OK"
