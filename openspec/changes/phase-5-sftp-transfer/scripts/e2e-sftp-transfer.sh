#!/usr/bin/env bash
# Product loop: embedded SFTP fixture → HELM_SFTP_* / locations.connect →
# dual-pane file.copy local↔remote both directions → assert markers.
# Offline (127.0.0.1 only). Workspace settles each queued job before the next
# directive, so no sleep / jobs.wait is required.
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../../../.." && pwd)"
cd "$REPO_ROOT"

cargo build --release -p helm-cli
TARGET_DIR="${CARGO_TARGET_DIR:-${REPO_ROOT}/target}"
CLI="${TARGET_DIR}/release/helm-cli"
test -x "$CLI"

WORKDIR="${REPO_ROOT}/target/e2e-sftp-transfer"
rm -rf "$WORKDIR"
mkdir -p "$WORKDIR/home"
LOCAL_MARKER="local-to-remote.txt"
printf 'payload-local-to-remote\n' > "$WORKDIR/home/${LOCAL_MARKER}"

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

# Location id is deterministic: loc:sftp:{user}@{host}:{port}/
REMOTE_ID="loc:sftp:${USER}@${HOST}:${PORT}/"

# Dual-pane session:
#   left  = local workspace root (starts here; stays local)
#   right = SFTP mount after locations.open
# Active pane starts left → file.copy local→remote, then switch and copy remote→local.
SCRIPT=$(cat <<EOF
exec locations.connect
query locations
exec locations.open {"id":"${REMOTE_ID}","pane":"right"}
query path left
query path right
query window right
exec select.pattern {"pattern":"${LOCAL_MARKER}"}
exec file.copy
exec panel.switch
exec nav.refresh
query window right
exec select.pattern {"pattern":"${MARKER}"}
exec file.copy
exec panel.switch
exec nav.refresh
query window left
EOF
)

OUT="$(printf '%s\n' "$SCRIPT" | "$CLI" workspace --root "$WORKDIR/home")"
printf '%s\n' "$OUT"

printf '%s\n' "$OUT" | rg -q 'kind=remote'
printf '%s\n' "$OUT" | rg -q "id=${REMOTE_ID}"
printf '%s\n' "$OUT" | rg -q "^path: /remote/sftp/"
# Fixture marker visible on remote before/after local→remote copy.
printf '%s\n' "$OUT" | rg -q "^${MARKER}$"
# Local→remote: remote listing after refresh shows the local marker.
printf '%s\n' "$OUT" | rg -q "^${LOCAL_MARKER}$"
# Remote→local: fixture marker bytes landed on the local workspace root.
test -f "$WORKDIR/home/${MARKER}"
test "$(cat "$WORKDIR/home/${MARKER}")" = "e2e-ok"
# Local listing after refresh includes the remote marker name.
printf '%s\n' "$OUT" | rg -q "^${MARKER}$"

echo SFTP_TRANSFER_E2E_OK
