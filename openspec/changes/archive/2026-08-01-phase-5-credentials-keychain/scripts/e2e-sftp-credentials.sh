#!/usr/bin/env bash
# Product loop: fixture SFTP → accept-new host key → connect with password
# → reconnect using learned known_hosts (no accept-new, no insecure).
# Offline (127.0.0.1 only). Does not require OS Secret Service.
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../../../.." && pwd)"
cd "$REPO_ROOT"

# Always rebuild the binary this script will run (avoid a stale release
# preferred over a freshly compiled debug).
cargo build -p helm-cli
TARGET_DIR="${CARGO_TARGET_DIR:-${REPO_ROOT}/target}"
CLI="${TARGET_DIR}/debug/helm-cli"
test -x "$CLI"

WORKDIR="${REPO_ROOT}/target/e2e-sftp-credentials"
rm -rf "$WORKDIR"
mkdir -p "$WORKDIR/home"
KNOWN_HOSTS="${WORKDIR}/known_hosts"

FIXTURE_LOG="${WORKDIR}/fixture.log"
"$CLI" sftp-fixture >"$FIXTURE_LOG" 2>&1 &
FIXTURE_PID=$!
cleanup() {
  kill "$FIXTURE_PID" 2>/dev/null || true
  wait "$FIXTURE_PID" 2>/dev/null || true
}
trap cleanup EXIT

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

REMOTE_ID="loc:sftp:${USER}@${HOST}:${PORT}/"
SCRIPT1="${WORKDIR}/accept-new.txt"
{
  echo "exec locations.connect {\"host\":\"${HOST}\",\"port\":${PORT},\"username\":\"${USER}\",\"password\":\"${PASS}\",\"remote_root\":\"/\",\"accept_new_host_key\":true,\"known_hosts_path\":\"${KNOWN_HOSTS}\"}"
  echo "exec locations.list {}"
  echo "exec locations.disconnect {\"id\":\"${REMOTE_ID}\"}"
} >"$SCRIPT1"

OUT1="${WORKDIR}/accept-new.out"
"$CLI" workspace --root "$WORKDIR/home" <"$SCRIPT1" >"$OUT1" 2>&1 || {
  echo "accept-new connect failed:" >&2
  cat "$OUT1" >&2
  exit 1
}
test -s "$KNOWN_HOSTS"
rg -q "$HOST" "$KNOWN_HOSTS"

SCRIPT2="${WORKDIR}/reuse-known.txt"
{
  echo "exec locations.connect {\"host\":\"${HOST}\",\"port\":${PORT},\"username\":\"${USER}\",\"password\":\"${PASS}\",\"remote_root\":\"/\",\"accept_new_host_key\":false,\"known_hosts_path\":\"${KNOWN_HOSTS}\"}"
  echo "exec locations.list {}"
} >"$SCRIPT2"

OUT2="${WORKDIR}/reuse-known.out"
"$CLI" workspace --root "$WORKDIR/home" <"$SCRIPT2" >"$OUT2" 2>&1 || {
  echo "reuse known_hosts connect failed:" >&2
  cat "$OUT2" >&2
  exit 1
}

# Refuse without known_hosts / accept-new / insecure.
EMPTY_KNOWN="${WORKDIR}/empty_known_hosts"
: >"$EMPTY_KNOWN"
SCRIPT3="${WORKDIR}/refuse.txt"
{
  echo "exec locations.connect {\"host\":\"${HOST}\",\"port\":${PORT},\"username\":\"${USER}\",\"password\":\"${PASS}\",\"remote_root\":\"/\",\"accept_new_host_key\":false,\"known_hosts_path\":\"${EMPTY_KNOWN}\"}"
} >"$SCRIPT3"
OUT3="${WORKDIR}/refuse.out"
set +e
"$CLI" workspace --root "$WORKDIR/home" <"$SCRIPT3" >"$OUT3" 2>&1
STATUS=$?
set -e
if rg -qi 'host key|HostKeyUntrusted|not trusted|fingerprint' "$OUT3"; then
  :
elif [[ "$STATUS" -ne 0 ]]; then
  :
else
  if ! rg -qi 'error|fail|refused|untrusted' "$OUT3"; then
    echo "expected host-key refusal, got:" >&2
    cat "$OUT3" >&2
    exit 1
  fi
fi

echo SFTP_CREDENTIALS_E2E_OK
