#!/usr/bin/env bash
# Headless product loop: helm-cli SMB save, already-mounted Open, failing
# gio mount, gio invoke on miss, and auto-reconnect skip-if-listed.
# PATH-hijacks gio (mount argv). Never contacts a real NAS.
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../../../.." && pwd)"
cd "$REPO_ROOT"
test -f Cargo.toml

mkdir -p "${REPO_ROOT}/target"
WORKDIR="$(mktemp -d "${REPO_ROOT}/target/e2e-smb-open-uses-os-mount.XXXXXX")"
cleanup() {
  case "$WORKDIR" in
    "${REPO_ROOT}/target/e2e-smb-open-uses-os-mount."*) rm -rf -- "$WORKDIR" ;;
    *) echo "refusing to remove unexpected workdir: $WORKDIR" >&2 ;;
  esac
}
trap cleanup EXIT

on_error() {
  local status=$?
  echo "SMB open-uses-os-mount product loop failed (exit $status)" >&2
  for log in "$WORKDIR"/*.out "$WORKDIR"/*.err "$WORKDIR"/*.log "$WORKDIR"/*.toml "$WORKDIR"/*.json; do
    [[ -f "$log" ]] || continue
    echo "--- $log ---" >&2
    sed -n '1,240p' "$log" >&2
  done
  exit "$status"
}
trap on_error ERR

cargo build -p helm-cli
TARGET_DIR="${CARGO_TARGET_DIR:-${REPO_ROOT}/target}"
CLI="${TARGET_DIR}/debug/helm-cli"
test -x "$CLI"

NICK="media"
HOST="atheneum"
SHARE="multimedia"

mkdir -p \
  "$WORKDIR/home" \
  "$WORKDIR/mnt/fileserver.lan/docs" \
  "$WORKDIR/mnt/${HOST}/${SHARE}" \
  "$WORKDIR/bin-ok" \
  "$WORKDIR/bin-fail" \
  "$WORKDIR/store"

printf 'home-marker\n' >"$WORKDIR/home/home-marker.txt"
printf 'loser-marker\n' >"$WORKDIR/mnt/fileserver.lan/docs/loser-marker.txt"
printf 'share-marker\n' >"$WORKDIR/mnt/${HOST}/${SHARE}/share-marker.txt"

LOSER_ROOT="$WORKDIR/mnt/fileserver.lan/docs"
MATCH_ROOT="$WORKDIR/mnt/${HOST}/${SHARE}"
STORE="$WORKDIR/store/connections.toml"
MATCH_FIXTURE="$WORKDIR/drives-match.json"
LOSER_FIXTURE="$WORKDIR/drives-loser-only.json"

python3 - "$MATCH_FIXTURE" "$LOSER_FIXTURE" "$LOSER_ROOT" "$MATCH_ROOT" "$HOST" <<'PY'
import json
import sys

match_path, loser_path, loser_root, match_root, host = sys.argv[1:6]
loser = {"root": loser_root, "label": "fileserver.lan", "kind": "network"}
winner = {"root": match_root, "label": host, "kind": "network"}
with open(match_path, "w", encoding="utf-8") as fh:
    json.dump([loser, winner], fh)
    fh.write("\n")
with open(loser_path, "w", encoding="utf-8") as fh:
    json.dump([loser], fh)
    fh.write("\n")
PY

PREVIEW_OUT="$WORKDIR/preview.out"
"$CLI" smb-assist "$HOST" "$SHARE" >"$PREVIEW_OUT"
URL="$(sed -n 's/^url: //p' "$PREVIEW_OUT" | head -n1)"
test -n "$URL"
rg -q '^os: linux$' "$PREVIEW_OUT"
rg -Fq "gio mount '$URL'" "$PREVIEW_OUT"

write_recorder() {
  local dest="$1"
  local log="$2"
  local prefix="$3"
  local exit_code="$4"
  cat >"$dest" <<EOF
#!/bin/sh
{
  printf '%s' '$prefix'
  for arg in "\$@"; do
    printf ' %s' "\$arg"
  done
  printf '\\n'
} >>'$log'
if [ '$exit_code' != 0 ]; then
  echo 'gvfs: host unreachable' >&2
fi
exit $exit_code
EOF
  chmod 755 "$dest"
}

XDG_OK_LOG="$WORKDIR/xdg-open-ok.log"
GIO_OK_LOG="$WORKDIR/gio-ok.log"
XDG_FAIL_LOG="$WORKDIR/xdg-open-fail.log"
GIO_FAIL_LOG="$WORKDIR/gio-fail.log"
: >"$XDG_OK_LOG"
: >"$GIO_OK_LOG"
: >"$XDG_FAIL_LOG"
: >"$GIO_FAIL_LOG"

write_recorder "$WORKDIR/bin-ok/xdg-open" "$XDG_OK_LOG" "xdg-open" 0
write_recorder "$WORKDIR/bin-ok/gio" "$GIO_OK_LOG" "gio" 0
write_recorder "$WORKDIR/bin-fail/xdg-open" "$XDG_FAIL_LOG" "xdg-open" 1
write_recorder "$WORKDIR/bin-fail/gio" "$GIO_FAIL_LOG" "gio" 1

assert_secret_free() {
  local label="$1"
  shift
  local combined
  combined="$(cat "$@" 2>/dev/null || true)"
  local lower
  lower="$(printf '%s\n' "$combined" | tr '[:upper:]' '[:lower:]')"
  if printf '%s\n' "$lower" | rg -q 'password|passwd'; then
    echo "$label leaked a password field" >&2
    printf '%s\n' "$combined" >&2
    exit 1
  fi
}

assert_no_handler_success() {
  local label="$1"
  local text="$2"
  local lower
  lower="$(printf '%s\n' "$text" | tr '[:upper:]' '[:lower:]')"
  if printf '%s\n' "$lower" | rg -q 'file manager opened|handler: opened'; then
    echo "$label printed a file-manager success line" >&2
    printf '%s\n' "$text" >&2
    exit 1
  fi
}

assert_no_xdg() {
  local label="$1"
  local log="$2"
  if rg -q '^xdg-open ' "$log"; then
    echo "$label must not use the URL handler:" >&2
    cat "$log" >&2
    exit 1
  fi
}

# --- saved: TOML kind=smb, share present, no password ---
"$CLI" connections save \
  --nickname "$NICK" \
  --kind smb \
  --host "$HOST" \
  --share "$SHARE" \
  --auto-reconnect \
  --store "$STORE" >/dev/null

test -f "$STORE"
rg -q 'kind = "smb"' "$STORE"
rg -q "share = \"$SHARE\"" "$STORE"
rg -q "host = \"$HOST\"" "$STORE"
rg -q "nickname = \"$NICK\"" "$STORE"
rg -q 'auto_reconnect = true' "$STORE"
if rg -qi 'password' "$STORE"; then
  echo "connections.toml must not contain a password field:" >&2
  cat "$STORE" >&2
  exit 1
fi

# --- listed: CLI list line is smb host/share, no password ---
LIST_OUT="$WORKDIR/list.out"
"$CLI" connections list --store "$STORE" >"$LIST_OUT"
rg -q "nickname=${NICK}" "$LIST_OUT"
rg -q 'kind=smb' "$LIST_OUT"
rg -q "host=${HOST}" "$LIST_OUT"
rg -q "share=${SHARE}" "$LIST_OUT"
if rg -qi 'password' "$LIST_OUT"; then
  echo "connections list must not print a password field:" >&2
  cat "$LIST_OUT" >&2
  exit 1
fi

# --- already_mounted: matching Location listed → Open succeeds without spawn ---
: >"$XDG_OK_LOG"
: >"$GIO_OK_LOG"
OPEN_OUT="$WORKDIR/open.out"
OPEN_ERR="$WORKDIR/open.err"
PATH="$WORKDIR/bin-ok:$PATH" "$CLI" smb-assist "$HOST" "$SHARE" --open --drives-fixture "$MATCH_FIXTURE" \
  >"$OPEN_OUT" 2>"$OPEN_ERR"
rg -q 'kind=network' "$OPEN_OUT"
rg -Fq "$MATCH_ROOT" "$OPEN_OUT"
if rg -F "$LOSER_ROOT" "$OPEN_OUT"; then
  echo "smb-assist --open must not name the loser Network drive:" >&2
  cat "$OPEN_OUT" >&2
  exit 1
fi
if rg -q 'loc:sftp:' "$OPEN_OUT"; then
  echo "smb-assist --open must not name an SFTP Location:" >&2
  cat "$OPEN_OUT" >&2
  exit 1
fi
assert_no_handler_success "smb-assist --open already-mounted" "$(cat "$OPEN_OUT" "$OPEN_ERR")"
assert_secret_free "smb-assist --open already-mounted" "$OPEN_OUT" "$OPEN_ERR"
assert_no_xdg "already-mounted Open" "$XDG_OK_LOG"
if rg -q '^gio ' "$GIO_OK_LOG"; then
  echo "already-mounted Open must not spawn gio:" >&2
  cat "$GIO_OK_LOG" >&2
  exit 1
fi

# --- opener_failed: failing gio + loser-only drives → non-zero, gio recorded ---
FAIL_OUT="$WORKDIR/opener-fail.out"
FAIL_ERR="$WORKDIR/opener-fail.err"
FAIL_STATUS=0
PATH="$WORKDIR/bin-fail:$PATH" "$CLI" smb-assist "$HOST" "$SHARE" --open \
  --drives-fixture "$LOSER_FIXTURE" \
  >"$FAIL_OUT" 2>"$FAIL_ERR" || FAIL_STATUS=$?
if [ "$FAIL_STATUS" -eq 0 ]; then
  echo "opener failure must fail the process:" >&2
  cat "$FAIL_OUT" "$FAIL_ERR" >&2
  exit 1
fi
FAIL_TEXT="$(cat "$FAIL_OUT" "$FAIL_ERR")"
assert_no_handler_success "smb-assist opener failure" "$FAIL_TEXT"
assert_secret_free "smb-assist opener failure" "$FAIL_OUT" "$FAIL_ERR"
FAIL_LOWER="$(printf '%s\n' "$FAIL_TEXT" | tr '[:upper:]' '[:lower:]')"
if ! printf '%s\n' "$FAIL_LOWER" | rg -q 'gvfs|unreachable|failed|did not appear'; then
  echo "opener failure must print a typed reason:" >&2
  printf '%s\n' "$FAIL_TEXT" >&2
  exit 1
fi
if rg -F "$MATCH_ROOT" "$FAIL_OUT" "$FAIL_ERR"; then
  echo "opener failure must not name a matching Location:" >&2
  printf '%s\n' "$FAIL_TEXT" >&2
  exit 1
fi
rg -Fq "gio mount $URL" "$GIO_FAIL_LOG"
assert_no_xdg "opener failure" "$XDG_FAIL_LOG"

# --- gio_invoked: successful-exit gio + loser-only → miss, gio recorded, no xdg-open ---
: >"$XDG_OK_LOG"
: >"$GIO_OK_LOG"
MISS_OUT="$WORKDIR/miss.out"
MISS_ERR="$WORKDIR/miss.err"
MISS_STATUS=0
PATH="$WORKDIR/bin-ok:$PATH" "$CLI" smb-assist "$HOST" "$SHARE" --open \
  --drives-fixture "$LOSER_FIXTURE" \
  >"$MISS_OUT" 2>"$MISS_ERR" || MISS_STATUS=$?
if [ "$MISS_STATUS" -eq 0 ]; then
  echo "miss after gio must fail the process:" >&2
  cat "$MISS_OUT" "$MISS_ERR" >&2
  exit 1
fi
MISS_TEXT="$(cat "$MISS_OUT" "$MISS_ERR")"
assert_no_handler_success "smb-assist miss after gio" "$MISS_TEXT"
assert_secret_free "smb-assist miss after gio" "$MISS_OUT" "$MISS_ERR"
MISS_LOWER="$(printf '%s\n' "$MISS_TEXT" | tr '[:upper:]' '[:lower:]')"
if ! printf '%s\n' "$MISS_LOWER" | rg -q 'did not appear'; then
  echo "miss after gio must print share-did-not-appear:" >&2
  printf '%s\n' "$MISS_TEXT" >&2
  exit 1
fi
rg -Fq "gio mount $URL" "$GIO_OK_LOG"
assert_no_xdg "miss after gio" "$XDG_OK_LOG"

# --- connect already-mounted: matching Location, no spawn ---
: >"$XDG_OK_LOG"
: >"$GIO_OK_LOG"
CONNECT_OUT="$WORKDIR/connect.out"
CONNECT_ERR="$WORKDIR/connect.err"
PATH="$WORKDIR/bin-ok:$PATH" "$CLI" connections connect "$NICK" \
  --store "$STORE" \
  --drives-fixture "$MATCH_FIXTURE" \
  --root "$WORKDIR/home" \
  >"$CONNECT_OUT" 2>"$CONNECT_ERR"
rg -q "^connected: nickname=${NICK} " "$CONNECT_OUT"
rg -q 'kind=network' "$CONNECT_OUT"
rg -Fq "$MATCH_ROOT" "$CONNECT_OUT"
if rg -F "$LOSER_ROOT" "$CONNECT_OUT"; then
  echo "connections connect must not name the loser Network drive:" >&2
  cat "$CONNECT_OUT" >&2
  exit 1
fi
assert_no_handler_success "connections connect" "$(cat "$CONNECT_OUT" "$CONNECT_ERR")"
assert_secret_free "connections connect" "$CONNECT_OUT" "$CONNECT_ERR"
assert_no_xdg "already-mounted connect" "$XDG_OK_LOG"
if rg -q '^gio ' "$GIO_OK_LOG"; then
  echo "already-mounted connect must not spawn gio:" >&2
  cat "$GIO_OK_LOG" >&2
  exit 1
fi

# --- autoreconnect: already-listed matching Location succeeds without spawn ---
: >"$XDG_OK_LOG"
: >"$GIO_OK_LOG"
AUTO_OUT="$WORKDIR/auto.out"
AUTO_ERR="$WORKDIR/auto.err"
printf 'query locations\n' | PATH="$WORKDIR/bin-ok:$PATH" "$CLI" workspace \
  --root "$WORKDIR/home" \
  --connections-store "$STORE" \
  --drives-fixture "$MATCH_FIXTURE" \
  --settings-store "$WORKDIR/store/settings.toml" \
  --hotlist-store "$WORKDIR/store/hotlist.toml" \
  --session-store "$WORKDIR/store/session.toml" \
  >"$AUTO_OUT" 2>"$AUTO_ERR"
rg -q "^auto-reconnect: nickname=${NICK}$" "$AUTO_OUT"
assert_no_xdg "auto-reconnect already-mounted" "$XDG_OK_LOG"
if rg -q '^gio ' "$GIO_OK_LOG"; then
  echo "already-mounted auto-reconnect must not spawn gio:" >&2
  cat "$GIO_OK_LOG" >&2
  exit 1
fi
assert_secret_free "auto-reconnect" "$AUTO_OUT" "$AUTO_ERR" "$STORE" "$LIST_OUT"
assert_no_handler_success "auto-reconnect" "$(cat "$AUTO_OUT" "$AUTO_ERR")"

echo "SMB_OPEN_USES_OS_MOUNT_OK saved=true listed=true already_mounted=true opener_failed=true gio_invoked=true autoreconnect=true secrets=false"
