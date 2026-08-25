#!/usr/bin/env bash
# Product loop: viewer-dialog-redesign — desktop webview leg.
#
# Rebuilds the frontend dist (fast/incremental via vite — always run so a
# stale dist can never mask a regression), then ensures an e2e-testing
# desktop binary exists (building one only if it is missing), and drives
# the packaged WebKitGTK webview through the redesigned F3 viewer dialog's
# Playwright spec (`e2e/viewer-dialog.spec.ts`) — real large-default sizing,
# a real maximize-button click, a real Alt+Enter restore, both surviving a
# real close/reopen through core's settings store, a real search-button
# open + fixture-specific match, and a real status-bar meta read, all
# against the actual product.
#
# This step alone would fail against a stubbed command handler: it asserts
# on rendered DOM after real IPC round trips (view.open / UpdateSettings /
# view.search), not on any local fixture alone.
#
# The core/CLI leg (`viewer.maximized_f3` settings round trip) is proven
# separately by the `core-settings-suites` step in this change's e2e.json.
set -euo pipefail

REPO_ROOT="$(git -C "$(dirname "${BASH_SOURCE[0]}")" rev-parse --show-toplevel)"
cd "$REPO_ROOT"
test -f Cargo.toml

fail() {
  echo "VIEWER_DIALOG_E2E FAILED: $1" >&2
  exit 1
}

FRONTEND_DIR="$REPO_ROOT/apps/helm-desktop/frontend"
[ -d "$FRONTEND_DIR" ] || fail "frontend directory missing: $FRONTEND_DIR"

echo "== rebuilding the frontend dist =="
(cd "$FRONTEND_DIR" && npm run build) || fail "frontend build failed"

BINARY="$REPO_ROOT/target/release/helm-desktop"
# Always run the build: cargo is incremental, so an up-to-date binary is a
# fast no-op, while a skipped build could silently test stale Rust.
echo "== building the e2e-testing desktop binary =="
cargo build -p helm-desktop --features e2e-testing --release \
  || fail "desktop e2e-testing binary build failed"
test -x "$BINARY" || fail "helm-desktop binary missing after build: $BINARY"

export HELM_DESKTOP_BIN="$BINARY"

echo "== running e2e/viewer-dialog.spec.ts against the real webview =="
(cd "$FRONTEND_DIR" && npm run test:e2e -- e2e/viewer-dialog.spec.ts) \
  || fail "viewer-dialog.spec.ts failed"

echo "VIEWER_DIALOG_E2E_OK"
