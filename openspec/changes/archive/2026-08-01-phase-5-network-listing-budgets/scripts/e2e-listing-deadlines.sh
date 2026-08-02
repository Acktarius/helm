#!/usr/bin/env bash
# Product loop: FakeVfs --hang-list fixture → navigate without waiting →
# mid-hang query listing-status / query window stay non-blocking → wait for
# Failed + ListingTimeout. No real NFS/FUSE required.
# Asserts domain side effects (enumeration phase/error), not wall-clock 50ms.
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../../../.." && pwd)"
cd "$REPO_ROOT"

cargo build --release -p helm-cli --features dev-fixtures
TARGET_DIR="${CARGO_TARGET_DIR:-${REPO_ROOT}/target}"
CLI="${TARGET_DIR}/release/helm-cli"
test -x "$CLI"

# --root is required by clap but unused for mounts when --hang-list is set.
FIXTURE="${REPO_ROOT}/target/e2e-listing-deadlines"
rm -rf "$FIXTURE"
mkdir -p "$FIXTURE"

HANG_NAME="hung"

START_NS="$(date +%s%N)"
OUT="$(
  printf '%s\n' \
    'exec-nowait cursor.first' \
    'exec-nowait nav.enter' \
    'query path left' \
    'query listing-status left' \
    'query window left' \
    'wait' \
    'query listing-status left' \
    | "$CLI" workspace --root "$FIXTURE" --hang-list "$HANG_NAME"
)"
END_NS="$(date +%s%N)"
ELAPSED_MS=$(( (END_NS - START_NS) / 1000000 ))

printf '%s\n' "$OUT"
echo "elapsed_ms=${ELAPSED_MS}"

# Navigate into the hung path returned (open did not block the script forever).
printf '%s\n' "$OUT" | rg -q "^path: /${HANG_NAME}$"

# Mid-hang (before wait): phase must be in-flight or already timed out — never
# a silent Complete success with no error while list is hung.
MID_PHASE="$(printf '%s\n' "$OUT" | rg '^enumeration_phase: ' | head -n1 | sed 's/^enumeration_phase: //')"
case "$MID_PHASE" in
  Streaming|Slow|Failed) ;;
  *)
    echo "mid-hang phase unexpected: ${MID_PHASE:-<missing>}" >&2
    exit 1
    ;;
esac

# After wait: first-batch deadline (~200ms default) → Failed + ListingTimeout.
printf '%s\n' "$OUT" | rg -q '^enumeration_phase: Failed$'
printf '%s\n' "$OUT" | rg -q '^listing_error: ListingTimeout$'

# Whole product loop must finish in seconds (not hard-deadline 30s / hang forever).
# Generous CI margin — not an exact 50ms/200ms gate.
if [ "$ELAPSED_MS" -gt 10000 ]; then
  echo "hung-list product loop took ${ELAPSED_MS}ms (>10s); open/query likely blocked" >&2
  exit 1
fi

echo LISTING_DEADLINES_E2E_OK
