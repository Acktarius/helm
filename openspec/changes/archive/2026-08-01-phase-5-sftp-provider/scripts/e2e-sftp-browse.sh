#!/usr/bin/env bash
# Product loop: embedded SFTP fixture → HELM_SFTP_* / locations.connect →
# locations.open → query window shows remote marker. Offline (127.0.0.1 only).
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../../../.." && pwd)"
cd "$REPO_ROOT"

cargo build --release -p helm-cli
TARGET_DIR="${CARGO_TARGET_DIR:-${REPO_ROOT}/target}"
CLI="${TARGET_DIR}/release/helm-cli"
test -x "$CLI"

WORKDIR="${REPO_ROOT}/target/e2e-sftp-browse"
rm -rf "$WORKDIR"
mkdir -p "$WORKDIR/home"
printf 'local-only\n' > "$WORKDIR/home/local.txt"

FIXTURE_LOG="${WORKDIR}/fixture.log"
"$CLI" sftp-fixture >"$FIXTURE_LOG" 2>&1 &
FIXTURE_PID=$!
cleanup() {
  kill "$FIXTURE_PID" 2>/dev/null || true
  wait "$FIXTURE_PID" 2>/dev/null || true
}
trap cleanup EXIT

# Wait for the fixture ready line.
for _ in $(seq 1 200); do
  if rg -q '^SFTP_FIXTURE ' "$FIXTURE_LOG" 2>/dev/null; then
    break
  fi
  if ! kill -0 "$FIXTURE_PID" 2>/dev/null; then
    echo "sftp-fixture exited early:" >&2
    cat "$FIXTURE_LOG" >&2 || true
    exit 1
  fi
  sleep 0.05
done
rg -q '^SFTP_FIXTURE ' "$FIXTURE_LOG"

LINE="$(rg '^SFTP_FIXTURE ' "$FIXTURE_LOG" | head -n1)"
HOST="$(printf '%s\n' "$LINE" | tr ' ' '\n' | rg '^host=' | head -n1 | sed 's/^host=//')"
PORT="$(printf '%s\n' "$LINE" | tr ' ' '\n' | rg '^port=' | head -n1 | sed 's/^port=//')"
USER="$(printf '%s\n' "$LINE" | tr ' ' '\n' | rg '^user=' | head -n1 | sed 's/^user=//')"
PASS="$(printf '%s\n' "$LINE" | tr ' ' '\n' | rg '^password=' | head -n1 | sed 's/^password=//')"
MARKER="$(printf '%s\n' "$LINE" | tr ' ' '\n' | rg '^marker=' | head -n1 | sed 's/^marker=//')"
test -n "$HOST" && test -n "$PORT" && test -n "$USER" && test -n "$PASS"
MARKER="${MARKER:-remote-marker.txt}"

export HELM_SFTP_HOST="$HOST"
export HELM_SFTP_PORT="$PORT"
export HELM_SFTP_USER="$USER"
export HELM_SFTP_PASSWORD="$PASS"
export HELM_SFTP_REMOTE_ROOT="/"
# Fixture host keys are ephemeral — accept for this product-loop only.
export HELM_SFTP_INSECURE_ACCEPT_ANY_HOST_KEY=true

# One workspace session: connect (env defaults), list, open remote, assert window.
# Location id is deterministic: loc:sftp:{user}@{host}:{port}/
REMOTE_ID="loc:sftp:${USER}@${HOST}:${PORT}/"

OUT="$(
  printf '%s\n' \
    'exec locations.connect' \
    'query locations' \
    "exec locations.open {\"id\":\"${REMOTE_ID}\",\"pane\":\"left\"}" \
    'query path left' \
    'query window left' \
    | "$CLI" workspace --root "$WORKDIR/home"
)"
printf '%s\n' "$OUT"

printf '%s\n' "$OUT" | rg -q 'kind=remote'
printf '%s\n' "$OUT" | rg -q "id=${REMOTE_ID}"
printf '%s\n' "$OUT" | rg -q "^path: /remote/sftp/"
printf '%s\n' "$OUT" | rg -q "^${MARKER}$"
if printf '%s\n' "$OUT" | rg -q '^local\.txt$'; then
  echo "local home marker must not appear after remote open" >&2
  exit 1
fi

echo SFTP_BROWSE_E2E_OK
