#!/usr/bin/env bash
# Product loop: embedded SFTP fixture → dual-pane file.copy local→remote →
# SIGUSR1 mid-transfer (disconnect_clients) → assert dest bytes match source.
# Offline (127.0.0.1 only). Fail-closed if disconnect cannot be shown mid-flight
# (staging must appear on the fixture root before SIGUSR1, while workspace runs).
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../../../.." && pwd)"
cd "$REPO_ROOT"

cargo build --release -p helm-cli
TARGET_DIR="${CARGO_TARGET_DIR:-${REPO_ROOT}/target}"
CLI="${TARGET_DIR}/release/helm-cli"
test -x "$CLI"

WORKDIR="${REPO_ROOT}/target/e2e-sftp-reconnect"
rm -rf "$WORKDIR"
mkdir -p "$WORKDIR/home"

# Engine CHUNK is 64 KiB; size the payload from that constant so the copy is
# multi-chunk and mid-flight staging is observable. Expected digest is derived
# from the seeded file — never hardcoded from a brief.
CHUNK=$((64 * 1024))
PAYLOAD_BYTES=$((64 * CHUNK)) # 4 MiB
PAYLOAD_NAME="payload.bin"
python3 - "$WORKDIR/home/${PAYLOAD_NAME}" "$PAYLOAD_BYTES" <<'PY'
import pathlib, sys
path = pathlib.Path(sys.argv[1])
n = int(sys.argv[2])
path.write_bytes(bytes((i * 31 + 11) % 251 for i in range(n)))
PY
SRC_HASH="$(sha256sum "$WORKDIR/home/${PAYLOAD_NAME}" | awk '{print $1}')"
test -n "$SRC_HASH"

FIXTURE_LOG="${WORKDIR}/fixture.log"
"$CLI" sftp-fixture >"$FIXTURE_LOG" 2>&1 &
FIXTURE_PID=$!
WS_PID=""
cleanup() {
  if [[ -n "${WS_PID}" ]]; then
    kill "$WS_PID" 2>/dev/null || true
    wait "$WS_PID" 2>/dev/null || true
  fi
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
ROOT="$(printf '%s\n' "$LINE" | tr ' ' '\n' | rg '^root=' | head -n1 | sed 's/^root=//')"
test -n "$HOST" && test -n "$PORT" && test -n "$USER" && test -n "$PASS"
test -n "$ROOT" && test -d "$ROOT"

export HELM_SFTP_HOST="$HOST"
export HELM_SFTP_PORT="$PORT"
export HELM_SFTP_USER="$USER"
export HELM_SFTP_PASSWORD="$PASS"
export HELM_SFTP_REMOTE_ROOT="/"
export HELM_SFTP_INSECURE_ACCEPT_ANY_HOST_KEY=true

REMOTE_ID="loc:sftp:${USER}@${HOST}:${PORT}/"

SCRIPT=$(cat <<EOF
exec locations.connect
query locations
exec locations.open {"id":"${REMOTE_ID}","pane":"right"}
query path left
query path right
exec select.pattern {"pattern":"${PAYLOAD_NAME}"}
exec file.copy
EOF
)

WS_LOG="${WORKDIR}/workspace.log"
printf '%s\n' "$SCRIPT" | "$CLI" workspace --root "$WORKDIR/home" >"$WS_LOG" 2>&1 &
WS_PID=$!

# Fail closed: staging must appear on the fixture root while the workspace is
# still running — otherwise the disconnect would land after the copy finished.
STAGING=""
for _ in $(seq 1 600); do
  if ! kill -0 "$WS_PID" 2>/dev/null; then
    echo "workspace exited before mid-transfer staging appeared:" >&2
    cat "$WS_LOG" >&2 || true
    exit 1
  fi
  # shellcheck disable=SC2012
  STAGING="$(ls -1 "$ROOT"/.helm-staging.* 2>/dev/null | head -n1 || true)"
  if [[ -n "$STAGING" ]]; then
    break
  fi
  sleep 0.05
done
test -n "$STAGING" || {
  echo "timed out waiting for remote staging under $ROOT while copy in flight" >&2
  cat "$WS_LOG" >&2 || true
  exit 1
}

# Mid-flight disconnect while workspace (and therefore the copy job) is alive.
kill -0 "$WS_PID" 2>/dev/null || {
  echo "workspace finished before SIGUSR1 — disconnect would not be mid-transfer" >&2
  exit 1
}
kill -USR1 "$FIXTURE_PID"
for _ in $(seq 1 200); do
  if rg -q '^SFTP_FIXTURE_DISCONNECT$' "$FIXTURE_LOG" 2>/dev/null; then
    break
  fi
  sleep 0.05
done
rg -q '^SFTP_FIXTURE_DISCONNECT$' "$FIXTURE_LOG"

# Workspace must still have been running at signal time (already checked); now
# wait for reconnect+resume to settle the job.
set +e
wait "$WS_PID"
WS_STATUS=$?
set -e
WS_PID=""
if [[ "$WS_STATUS" -ne 0 ]]; then
  echo "workspace failed after mid-transfer disconnect (exit $WS_STATUS):" >&2
  cat "$WS_LOG" >&2 || true
  exit 1
fi

test -f "$ROOT/${PAYLOAD_NAME}"
DEST_HASH="$(sha256sum "$ROOT/${PAYLOAD_NAME}" | awk '{print $1}')"
test "$DEST_HASH" = "$SRC_HASH"

echo SFTP_RECONNECT_E2E_OK
