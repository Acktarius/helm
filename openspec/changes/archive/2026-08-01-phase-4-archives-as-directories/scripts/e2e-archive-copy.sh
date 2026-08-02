#!/usr/bin/env bash
# Product loop: fixture zip → workspace enter → ls → copy out → copy in → parent.
# Asserts domain side effects (listing names + dest file bytes), not just exit 0.
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../../../.." && pwd)"
cd "$REPO_ROOT"

cargo build --release -p helm-cli
TARGET_DIR="${CARGO_TARGET_DIR:-${REPO_ROOT}/target}"
CLI="${TARGET_DIR}/release/helm-cli"
test -x "$CLI"

# Fixture lives under the repo `target/` tree (not CARGO_TARGET_DIR) so paths stay stable.
FIXTURE="${REPO_ROOT}/target/e2e-archive"
rm -rf "$FIXTURE"
mkdir -p "$FIXTURE/dest"

MEMBER_NAME="hello.txt"
MEMBER_BYTES="hello-from-zip"
INJECT_NAME="inject.txt"
INJECT_BYTES="fresh-inject-bytes"

python3 - "$FIXTURE" "$MEMBER_NAME" "$MEMBER_BYTES" "$INJECT_NAME" "$INJECT_BYTES" <<'PY'
import pathlib
import sys
import zipfile

root = pathlib.Path(sys.argv[1])
member_name, member_bytes = sys.argv[2], sys.argv[3]
inject_name, inject_bytes = sys.argv[4], sys.argv[5]
with zipfile.ZipFile(root / "sample.zip", "w") as zf:
    zf.writestr(member_name, member_bytes)
(root / inject_name).write_text(inject_bytes, encoding="utf-8")
PY

# Listing under --root (dirs first, then files A–Z):
#   0 dest/  1 inject.txt  2 sample.zip
SCRIPT=$(cat <<EOF
exec cursor.to {"index":2}
exec nav.enter
query window left
exec select.pattern {"pattern":"${MEMBER_NAME}"}
exec panel.switch
exec cursor.to {"index":0}
exec nav.enter
exec panel.switch
exec file.copy
exec nav.parent
exec cursor.to {"index":1}
exec select.pattern {"pattern":"${INJECT_NAME}"}
exec panel.switch
exec nav.parent
exec cursor.to {"index":2}
exec nav.enter
exec panel.switch
exec file.copy
exec panel.switch
exec nav.refresh
query window right
exec nav.parent
query window right
EOF
)

OUT="$(printf '%s\n' "$SCRIPT" | "$CLI" workspace --root "$FIXTURE")"
printf '%s\n' "$OUT"

# Entered archive lists the known member.
printf '%s\n' "$OUT" | rg -q "^${MEMBER_NAME}$"

# Copy-out landed real bytes on disk in the sibling pane's directory.
test -f "$FIXTURE/dest/${MEMBER_NAME}"
test "$(cat "$FIXTURE/dest/${MEMBER_NAME}")" = "$MEMBER_BYTES"

# Copy-in rewrote the archive: both original member and inject are present.
python3 - "$FIXTURE/sample.zip" "$MEMBER_NAME" "$MEMBER_BYTES" "$INJECT_NAME" "$INJECT_BYTES" <<'PY'
import sys
import zipfile

path, member_name, member_bytes, inject_name, inject_bytes = sys.argv[1:6]
with zipfile.ZipFile(path) as zf:
    names = set(zf.namelist())
    assert member_name in names, names
    assert inject_name in names, names
    assert zf.read(member_name).decode("utf-8") == member_bytes
    assert zf.read(inject_name).decode("utf-8") == inject_bytes
print("ZIP_MEMBERS_OK", flush=True)
PY

# Workspace listing after copy-in showed the inject member.
printf '%s\n' "$OUT" | rg -q "^${INJECT_NAME}$"

echo ARCHIVE_COPY_OK
