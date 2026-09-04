#!/usr/bin/env bash
# Headless loop: CLI --open inherits stdio (gio stdin is not /dev/null) and
# skip-if-listed still avoids spawn. Never contacts a real NAS. Does not click
# a GTK login dialog (desktop-only; proven by helm-desktop tests + rebuild).
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../../../.." && pwd)"
cd "$REPO_ROOT"
test -f Cargo.toml

mkdir -p "${REPO_ROOT}/target"
WORKDIR="$(mktemp -d "${REPO_ROOT}/target/e2e-smb-open-gui-mount.XXXXXX")"
cleanup() {
  case "$WORKDIR" in
    "${REPO_ROOT}/target/e2e-smb-open-gui-mount."*) rm -rf -- "$WORKDIR" ;;
    *) echo "refusing to remove unexpected workdir: $WORKDIR" >&2 ;;
  esac
}
trap cleanup EXIT

cargo build -p helm-cli
TARGET_DIR="${CARGO_TARGET_DIR:-${REPO_ROOT}/target}"
CLI="${TARGET_DIR}/debug/helm-cli"
test -x "$CLI"

HOST="nas.local"
SHARE="Public"
mkdir -p "$WORKDIR/mnt/fileserver.lan/docs" "$WORKDIR/mnt/${HOST}/${SHARE}" "$WORKDIR/bin"
printf 'x\n' >"$WORKDIR/mnt/${HOST}/${SHARE}/marker.txt"
MATCH_ROOT="$WORKDIR/mnt/${HOST}/${SHARE}"
LOSER_ROOT="$WORKDIR/mnt/fileserver.lan/docs"
MATCH_FIXTURE="$WORKDIR/drives-match.json"
LOSER_FIXTURE="$WORKDIR/drives-loser.json"
GIO_LOG="$WORKDIR/gio.log"
GIO_STDIN="$WORKDIR/gio-stdin.txt"

python3 - "$MATCH_FIXTURE" "$LOSER_FIXTURE" "$LOSER_ROOT" "$MATCH_ROOT" "$HOST" <<'PY'
import json, sys
match_path, loser_path, loser_root, match_root, host = sys.argv[1:6]
loser = {"root": loser_root, "label": "fileserver.lan", "kind": "network"}
winner = {"root": match_root, "label": host, "kind": "network"}
open(match_path, "w", encoding="utf-8").write(json.dumps([loser, winner]) + "\n")
open(loser_path, "w", encoding="utf-8").write(json.dumps([loser]) + "\n")
PY

cat >"$WORKDIR/bin/gio" <<EOF
#!/usr/bin/env bash
echo "gio \$@" >>"$GIO_LOG"
readlink /proc/self/fd/0 >"$GIO_STDIN" || true
exit 1
EOF
chmod +x "$WORKDIR/bin/gio"

export PATH="$WORKDIR/bin:$PATH"

PREVIEW="$WORKDIR/preview.out"
"$CLI" smb-assist "$HOST" "$SHARE" >"$PREVIEW"
URL="$(sed -n 's/^url: //p' "$PREVIEW" | head -n1)"
test -n "$URL"
rg -Fq "gio mount '$URL'" "$PREVIEW"

# Already listed: must not spawn gio.
rm -f "$GIO_LOG"
set +e
"$CLI" smb-assist "$HOST" "$SHARE" --open --drives-fixture "$MATCH_FIXTURE" \
  >"$WORKDIR/skip.out" 2>"$WORKDIR/skip.err"
skip_status=$?
set -e
test "$skip_status" -eq 0
test ! -f "$GIO_LOG"

# Not listed: spawn gio; stdin must not be /dev/null (inherited stdio).
# Redirect CLI stdin from a real file so a swallowed (Stdio::null) child is
# distinguishable from inherit when this harness itself has stdin on /dev/null.
printf 'x\n' >"$WORKDIR/cli-stdin"
rm -f "$GIO_LOG" "$GIO_STDIN"
set +e
"$CLI" smb-assist "$HOST" "$SHARE" --open --drives-fixture "$LOSER_FIXTURE" \
  <"$WORKDIR/cli-stdin" >"$WORKDIR/miss.out" 2>"$WORKDIR/miss.err"
miss_status=$?
set -e
test "$miss_status" -ne 0
rg -Fq "gio mount $URL" "$GIO_LOG"
test -f "$GIO_STDIN"
stdin_target="$(cat "$GIO_STDIN")"
case "$stdin_target" in
  /dev/null) echo "gio stdin was /dev/null (Helm still swallows the prompt)" >&2; exit 1 ;;
esac

rg -v -i 'password|secret' "$WORKDIR"/*.out "$WORKDIR"/*.err "$PREVIEW" >/dev/null

echo "SMB_OPEN_GUI_MOUNT_OK gio_stdin_not_null=true skip_listed=true secrets=false"
