#!/usr/bin/env bash
# Offline product loop: real helm-cli workspace startup against the embedded
# SFTP fixture, followed by a visible non-fatal failure and the core's exact
# same-shaped-local collision regression.
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../../../../.." && pwd)"
cd "$REPO_ROOT"
test -f Cargo.toml

WORKDIR="$(mktemp -d "/tmp/helm-e2e-networking-auto-reconnect.XXXXXX")"
FIXTURE_PID=""
cleanup() {
  if [[ -n "$FIXTURE_PID" ]]; then
    kill "$FIXTURE_PID" 2>/dev/null || true
    wait "$FIXTURE_PID" 2>/dev/null || true
  fi
  case "$WORKDIR" in
    /tmp/helm-e2e-networking-auto-reconnect.*) rm -rf -- "$WORKDIR" ;;
    *) echo "refusing to remove unexpected workdir: $WORKDIR" >&2 ;;
  esac
}
trap cleanup EXIT

on_error() {
  local status=$?
  echo "networking auto-reconnect product loop failed (exit $status)" >&2
  for log in "$WORKDIR"/*.out "$WORKDIR"/*.err "$WORKDIR"/*.log; do
    [[ -f "$log" ]] || continue
    echo "--- $log ---" >&2
    sed -n '1,240p' "$log" >&2
  done
  exit "$status"
}
trap on_error ERR

BUILD_TARGET="${TMPDIR:-/tmp}/helm-networking-auto-reconnect-cargo-target"
CARGO_TARGET_DIR="$BUILD_TARGET" cargo build --release -p helm-cli
CLI="$BUILD_TARGET/release/helm-cli"
test -x "$CLI"

mkdir -p "$WORKDIR/local" "$WORKDIR/store"
printf 'local-decoy\n' >"$WORKDIR/local/local-marker.txt"

FIXTURE_LOG="$WORKDIR/fixture.log"
"$CLI" sftp-fixture >"$FIXTURE_LOG" 2>&1 &
FIXTURE_PID=$!
for _ in $(seq 1 200); do
  rg -q '^SFTP_FIXTURE ' "$FIXTURE_LOG" 2>/dev/null && break
  kill -0 "$FIXTURE_PID" 2>/dev/null || {
    echo "SFTP fixture exited before it became ready" >&2
    cat "$FIXTURE_LOG" >&2 || true
    exit 1
  }
  sleep 0.05
done
LINE="$(rg -m1 '^SFTP_FIXTURE ' "$FIXTURE_LOG")"
HOST="$(printf '%s\n' "$LINE" | tr ' ' '\n' | sed -n 's/^host=//p')"
PORT="$(printf '%s\n' "$LINE" | tr ' ' '\n' | sed -n 's/^port=//p')"
USER="$(printf '%s\n' "$LINE" | tr ' ' '\n' | sed -n 's/^user=//p')"
PASS="$(printf '%s\n' "$LINE" | tr ' ' '\n' | sed -n 's/^password=//p')"
test -n "$HOST" && test -n "$PORT" && test -n "$USER" && test -n "$PASS"

REMOTE_PATH="/remote/sftp/$HOST/$PORT/$USER"
CONNECTIONS="$WORKDIR/store/connections.toml"
cat >"$CONNECTIONS" <<EOF
[[connection]]
nickname = "Startup Vault"
kind = "sftp"
host = "$HOST"
port = $PORT
username = "$USER"
remote_root = "/"
auto_reconnect = true
EOF

write_session() {
  local target="$1"
  cat >"$target" <<EOF
version = 1
active_side = "left"
quick_view_enabled = false

[left]
active_tab = 0

[[left.tabs]]
path = "$REMOTE_PATH"

[right]
active_tab = 0

[[right.tabs]]
path = "$WORKDIR/local"
EOF
}

COMMON=(
  --root "$WORKDIR/local"
  --connections-store "$CONNECTIONS"
  --settings-store "$WORKDIR/store/settings.toml"
  --hotlist-store "$WORKDIR/store/hotlist.toml"
  --fake-credentials
  --sftp-host "$HOST"
  --sftp-port "$PORT"
  --sftp-user "$USER"
  --sftp-remote-root /
  --sftp-insecure-accept-any-host-key
)

SUCCESS_SESSION="$WORKDIR/store/success-session.toml"
write_session "$SUCCESS_SESSION"
SUCCESS_OUT="$WORKDIR/success.out"
SUCCESS_ERR="$WORKDIR/success.err"
printf 'query pane-chrome left\nquery window left\n' | "$CLI" workspace \
  "${COMMON[@]}" --sftp-password "$PASS" --session-store "$SUCCESS_SESSION" \
  >"$SUCCESS_OUT" 2>"$SUCCESS_ERR"

rg -q '^auto-reconnect: nickname=Startup Vault$' "$SUCCESS_OUT"
rg -q '"provider_kind":"Sftp"' "$SUCCESS_OUT"
rg -q '^remote-marker\.txt' "$SUCCESS_OUT"
test ! -s "$SUCCESS_ERR"

FAIL_SECRET='wrong-password-must-not-leak'
FAIL_SESSION="$WORKDIR/store/failure-session.toml"
write_session "$FAIL_SESSION"
FAIL_OUT="$WORKDIR/failure.out"
FAIL_ERR="$WORKDIR/failure.err"
printf 'query path left\n' | "$CLI" workspace \
  "${COMMON[@]}" --sftp-password "$FAIL_SECRET" --session-store "$FAIL_SESSION" \
  >"$FAIL_OUT" 2>"$FAIL_ERR"

rg -q 'auto-reconnect failed nickname=Startup Vault:' "$FAIL_ERR"
rg -q 'remote session restore failed pane=left tab=0 path=/remote/sftp/' "$FAIL_ERR"
rg -Fxq "path: $WORKDIR/local" "$FAIL_OUT"
if rg -Fq "$FAIL_SECRET" "$FAIL_OUT" "$FAIL_ERR"; then
  echo "startup diagnostics leaked the fixture password" >&2
  exit 1
fi

# Exact collision shape is proven below core through its public Workspace
# entry point because the real CLI's local mount maps VPath `/remote` to the
# host's OS root; the test uses a confined LocalProvider tempdir and verifies
# a real decoy file at that same virtual path is refused.
cargo test -q -p helm-core --test remote_pane_identity \
  missing_sftp_mount_refuses_a_same_shaped_local_path_and_reports_the_fallback

echo "NETWORKING_AUTO_RECONNECT_OK restored=true remote=true failure_visible=true collision_refused=true"
