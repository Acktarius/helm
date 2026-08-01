#!/usr/bin/env bash
# Product loop: pack zip → verify members; enter 7z → copy member out → byte compare.
# Asserts domain side effects (archive members + dest file bytes), not just exit 0.
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../../../.." && pwd)"
cd "$REPO_ROOT"

cargo build --release -p helm-cli
TARGET_DIR="${CARGO_TARGET_DIR:-${REPO_ROOT}/target}"
CLI="${TARGET_DIR}/release/helm-cli"
test -x "$CLI"

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
FIXTURE_7Z="${SCRIPT_DIR}/fixtures/sample.7z"
test -f "$FIXTURE_7Z"

# Fixture lives under the repo `target/` tree (not CARGO_TARGET_DIR) so paths stay stable.
FIXTURE="${REPO_ROOT}/target/e2e-pack-sevenz"
rm -rf "$FIXTURE"
mkdir -p "$FIXTURE/inbox" "$FIXTURE/outbox" "$FIXTURE/extract"

ALPHA_BYTES="alpha-pack-bytes"
BETA_BYTES="beta-pack-bytes"
SEVENZ_MEMBER="readme.txt"
SEVENZ_BYTES="hello-from-7z"

printf '%s' "$ALPHA_BYTES" > "$FIXTURE/inbox/alpha.txt"
printf '%s' "$BETA_BYTES" > "$FIXTURE/inbox/beta.txt"
printf 'leave-me' > "$FIXTURE/inbox/gamma.log"
cp "$FIXTURE_7Z" "$FIXTURE/sample.7z"

# ---------------------------------------------------------------------------
# Part 1 — pack: selection in inbox → bundle.zip in outbox
# Listing under --root (dirs first, then files A–Z):
#   0 extract/  1 inbox/  2 outbox/  3 sample.7z
# ---------------------------------------------------------------------------
PACK_SCRIPT=$(cat <<'EOF'
exec cursor.to {"index":1}
exec nav.enter
exec panel.switch
exec cursor.to {"index":2}
exec nav.enter
exec panel.switch
exec select.pattern {"pattern":"*.txt"}
exec file.pack {"name":"bundle.zip"}
EOF
)

PACK_OUT="$(printf '%s\n' "$PACK_SCRIPT" | "$CLI" workspace --root "$FIXTURE")"
printf '%s\n' "$PACK_OUT"

test -f "$FIXTURE/outbox/bundle.zip"
test -f "$FIXTURE/inbox/alpha.txt"
test -f "$FIXTURE/inbox/beta.txt"
test -f "$FIXTURE/inbox/gamma.log"

python3 - "$FIXTURE/outbox/bundle.zip" "$ALPHA_BYTES" "$BETA_BYTES" <<'PY'
import sys
import zipfile

path, alpha, beta = sys.argv[1:4]
with zipfile.ZipFile(path) as zf:
    names = set(zf.namelist())
    assert "alpha.txt" in names, names
    assert "beta.txt" in names, names
    assert "gamma.log" not in names, names
    assert zf.read("alpha.txt").decode("utf-8") == alpha
    assert zf.read("beta.txt").decode("utf-8") == beta
print("PACK_ZIP_MEMBERS_OK", flush=True)
PY

# ---------------------------------------------------------------------------
# Part 2 — 7z: enter sample.7z → copy readme.txt into extract/ → byte compare
# Fresh session; listing still: 0 extract/  1 inbox/  2 outbox/  3 sample.7z
# (bundle.zip is inside outbox/, not at root)
# ---------------------------------------------------------------------------
SEVENZ_SCRIPT=$(cat <<EOF
exec cursor.to {"index":3}
exec nav.enter
query window left
exec select.pattern {"pattern":"${SEVENZ_MEMBER}"}
exec panel.switch
exec cursor.to {"index":0}
exec nav.enter
exec panel.switch
exec file.copy
EOF
)

SEVENZ_OUT="$(printf '%s\n' "$SEVENZ_SCRIPT" | "$CLI" workspace --root "$FIXTURE")"
printf '%s\n' "$SEVENZ_OUT"

# Entered archive lists the known member.
printf '%s\n' "$SEVENZ_OUT" | rg -q "^${SEVENZ_MEMBER}$"

# Copy-out landed real bytes on disk in the sibling pane's directory.
test -f "$FIXTURE/extract/${SEVENZ_MEMBER}"
test "$(cat "$FIXTURE/extract/${SEVENZ_MEMBER}")" = "$SEVENZ_BYTES"

echo PACK_SEVENZ_OK
