#!/usr/bin/env bash
# Offline product loop for network identity, discovery dedupe, reconnect recovery,
# and non-blocking Network/Remote metadata preflight.
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../../../.." && pwd)"
cd "$REPO_ROOT"
test -f Cargo.toml

run_preparation() {
  npm --prefix apps/helm-desktop/frontend run test:e2e:list -- \
    e2e/network-location-identity.spec.ts
  cargo test -p helm-core --test network_navigation_preflight \
    remote_navigation_skips_metadata_preflight -- --exact
}

if [ "${1:-}" = "--prepare-only" ]; then
  run_preparation
  exit 0
fi
if [ "$#" -ne 0 ]; then
  echo "usage: $0 [--prepare-only]" >&2
  exit 2
fi

DESKTOP="${HELM_DESKTOP_BIN:-${CARGO_TARGET_DIR:-${REPO_ROOT}/target}/debug/helm-desktop}"
test -x "$DESKTOP" || {
  echo "e2e-featured desktop binary missing: $DESKTOP" >&2
  exit 1
}

cargo test -p helm-core --test network_navigation_preflight \
  remote_navigation_skips_metadata_preflight -- --exact

if command -v xdpyinfo >/dev/null 2>&1 && xdpyinfo >/dev/null 2>&1; then
  env WEBKIT_DISABLE_DMABUF_RENDERER=1 HELM_DESKTOP_BIN="$DESKTOP" \
    npm --prefix apps/helm-desktop/frontend run test:e2e -- \
    e2e/network-location-identity.spec.ts
else
  xvfb-run -a env WEBKIT_DISABLE_DMABUF_RENDERER=1 HELM_DESKTOP_BIN="$DESKTOP" \
    npm --prefix apps/helm-desktop/frontend run test:e2e -- \
    e2e/network-location-identity.spec.ts
fi

printf '%s\n' \
  'NETWORK_LOCATION_IDENTITY_OK label=1 breadcrumbs=1 dedupe=1 reconnect_open=1 reconnect_dismiss=1 metadata_nonblocking=1'
