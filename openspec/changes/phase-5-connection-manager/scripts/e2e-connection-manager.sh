#!/usr/bin/env bash
# Product loop: fixture SFTP → connections save/list/connect-by-nickname/
# delete + workspace auto-reconnect with FakeCredentialStore.
# Offline (127.0.0.1 only). Does not require OS Secret Service.
#
# Uses --connections-store for an isolated fixture TOML. Default-path attach
# (no flag → data_dir()/connections.toml via open_default) is covered by
# helm-cli unit tests on apply_workspace_connections.
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../../../.." && pwd)"
cd "$REPO_ROOT"

cargo build -p helm-cli
TARGET_DIR="${CARGO_TARGET_DIR:-${REPO_ROOT}/target}"
CLI="${TARGET_DIR}/debug/helm-cli"
test -x "$CLI"

WORKDIR="${REPO_ROOT}/target/e2e-connection-manager"
rm -rf "$WORKDIR"
mkdir -p "$WORKDIR/home"
STORE="${WORKDIR}/connections.toml"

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

NICK="fixture-nas"

# --- save → TOML has nickname, no password field ---
"$CLI" connections save \
  --nickname "$NICK" \
  --host "$HOST" \
  --user "$USER" \
  --port "$PORT" \
  --remote-root / \
  --store "$STORE"

test -f "$STORE"
rg -q "nickname = \"$NICK\"" "$STORE"
if rg -qi 'password' "$STORE"; then
  echo "connections.toml must not contain a password field:" >&2
  cat "$STORE" >&2
  exit 1
fi

# --- list shows nickname ---
LIST_OUT="${WORKDIR}/list.out"
"$CLI" connections list --store "$STORE" >"$LIST_OUT"
rg -q "nickname=${NICK}" "$LIST_OUT"

# --- connect-by-nickname → remote Location ---
CONNECT_OUT="${WORKDIR}/connect.out"
"$CLI" connections connect "$NICK" \
  --store "$STORE" \
  --password "$PASS" \
  --insecure-accept-any-host-key \
  --root "$WORKDIR/home" \
  >"$CONNECT_OUT" 2>&1 || {
  echo "connections connect failed:" >&2
  cat "$CONNECT_OUT" >&2
  exit 1
}
rg -q "connected: nickname=${NICK}" "$CONNECT_OUT"
rg -q "kind=remote" "$CONNECT_OUT"
rg -q "$HOST" "$CONNECT_OUT"

# Also prove workspace exec path + locations.list domain effect.
SCRIPT_CONNECT="${WORKDIR}/ws-connect.txt"
{
  echo "exec connections.connect {\"nickname\":\"${NICK}\",\"insecure_accept_any_host_key\":true}"
  echo "query locations"
} >"$SCRIPT_CONNECT"
WS_CONNECT_OUT="${WORKDIR}/ws-connect.out"
"$CLI" workspace \
  --root "$WORKDIR/home" \
  --connections-store "$STORE" \
  --no-auto-reconnect \
  --fake-credentials \
  --sftp-host "$HOST" \
  --sftp-port "$PORT" \
  --sftp-user "$USER" \
  --sftp-password "$PASS" \
  --sftp-insecure-accept-any-host-key \
  <"$SCRIPT_CONNECT" >"$WS_CONNECT_OUT" 2>&1 || {
  echo "workspace connections.connect failed:" >&2
  cat "$WS_CONNECT_OUT" >&2
  exit 1
}
rg -q "kind=remote" "$WS_CONNECT_OUT"
rg -q "$HOST" "$WS_CONNECT_OUT"

# --- delete removes ---
"$CLI" connections delete "$NICK" --store "$STORE"
LIST_AFTER="${WORKDIR}/list-after-delete.out"
"$CLI" connections list --store "$STORE" >"$LIST_AFTER"
if rg -q "nickname=${NICK}" "$LIST_AFTER"; then
  echo "nickname still listed after delete:" >&2
  cat "$LIST_AFTER" >&2
  exit 1
fi
if rg -q "nickname = \"$NICK\"" "$STORE" 2>/dev/null; then
  echo "nickname still in TOML after delete:" >&2
  cat "$STORE" >&2
  exit 1
fi

# --- auto-reconnect: open with auto_reconnect=true + fake credentials ---
"$CLI" connections save \
  --nickname "$NICK" \
  --host "$HOST" \
  --user "$USER" \
  --port "$PORT" \
  --remote-root / \
  --auto-reconnect \
  --store "$STORE"

SCRIPT_AUTO="${WORKDIR}/ws-auto.txt"
{
  echo "query locations"
} >"$SCRIPT_AUTO"
WS_AUTO_OUT="${WORKDIR}/ws-auto.out"
"$CLI" workspace \
  --root "$WORKDIR/home" \
  --connections-store "$STORE" \
  --fake-credentials \
  --sftp-host "$HOST" \
  --sftp-port "$PORT" \
  --sftp-user "$USER" \
  --sftp-password "$PASS" \
  --sftp-insecure-accept-any-host-key \
  <"$SCRIPT_AUTO" >"$WS_AUTO_OUT" 2>&1 || {
  echo "auto-reconnect workspace open failed:" >&2
  cat "$WS_AUTO_OUT" >&2
  exit 1
}
rg -q "auto-reconnect: nickname=${NICK}" "$WS_AUTO_OUT"
rg -q "kind=remote" "$WS_AUTO_OUT"
rg -q "$HOST" "$WS_AUTO_OUT"

# Opt-out: same store, --no-auto-reconnect → no remote solely from open.
SCRIPT_OPT="${WORKDIR}/ws-optout.txt"
{
  echo "query locations"
} >"$SCRIPT_OPT"
WS_OPT_OUT="${WORKDIR}/ws-optout.out"
"$CLI" workspace \
  --root "$WORKDIR/home" \
  --connections-store "$STORE" \
  --no-auto-reconnect \
  --fake-credentials \
  --sftp-host "$HOST" \
  --sftp-port "$PORT" \
  --sftp-user "$USER" \
  --sftp-password "$PASS" \
  --sftp-insecure-accept-any-host-key \
  <"$SCRIPT_OPT" >"$WS_OPT_OUT" 2>&1 || {
  echo "opt-out workspace open failed:" >&2
  cat "$WS_OPT_OUT" >&2
  exit 1
}
if rg -q "auto-reconnect: nickname=" "$WS_OPT_OUT"; then
  echo "opt-out must not auto-reconnect:" >&2
  cat "$WS_OPT_OUT" >&2
  exit 1
fi
if rg -q "kind=remote" "$WS_OPT_OUT"; then
  echo "opt-out must not mount remotes on open:" >&2
  cat "$WS_OPT_OUT" >&2
  exit 1
fi

echo CONNECTION_MANAGER_E2E_OK
