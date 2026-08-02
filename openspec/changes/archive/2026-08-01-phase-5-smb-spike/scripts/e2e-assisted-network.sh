#!/usr/bin/env bash
# Product loop: assisted OS-mount MVP — injectable network Location list→open
# plus `helm-cli drives --kind network --require-network` against the same
# fixture. No real NAS required (CI-safe).
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../../../.." && pwd)"
cd "$REPO_ROOT"

cargo build --release -p helm-cli
TARGET_DIR="${CARGO_TARGET_DIR:-${REPO_ROOT}/target}"
CLI="${TARGET_DIR}/release/helm-cli"
test -x "$CLI"

FIXTURE="${REPO_ROOT}/target/e2e-assisted-network"
rm -rf "$FIXTURE"
mkdir -p "$FIXTURE/home" "$FIXTURE/mnt/nas"

HOME_MARKER="marker-home.txt"
NAS_MARKER="marker-nas.txt"
printf 'home-bytes' > "$FIXTURE/home/${HOME_MARKER}"
printf 'nas-bytes' > "$FIXTURE/mnt/nas/${NAS_MARKER}"

DRIVES_JSON="${FIXTURE}/drives.json"
python3 - "$DRIVES_JSON" "$FIXTURE/home" "$FIXTURE/mnt/nas" <<'PY'
import json
import sys

path, home, nas = sys.argv[1:4]
payload = [
    {"root": home, "label": "home", "kind": "system"},
    {"root": nas, "label": "nas", "kind": "network"},
]
with open(path, "w", encoding="utf-8") as fh:
    json.dump(payload, fh, indent=2)
    fh.write("\n")
print("DRIVES_FIXTURE_OK", flush=True)
PY

# Operator verify surface: filter + require-network against fixture.
DRIVES_OUT="$("$CLI" drives --kind network --require-network --drives-fixture "$DRIVES_JSON")"
printf '%s\n' "$DRIVES_OUT"
printf '%s\n' "$DRIVES_OUT" | rg -q "$FIXTURE/mnt/nas"

LIST_OUT="$("$CLI" workspace --root "$FIXTURE/home" --drives-fixture "$DRIVES_JSON" <<'EOF'
query locations
EOF
)"
printf '%s\n' "$LIST_OUT"
printf '%s\n' "$LIST_OUT" | rg -q 'kind=network'
printf '%s\n' "$LIST_OUT" | rg -q 'label=nas'

NAS_LINE="$(printf '%s\n' "$LIST_OUT" | rg 'label=nas' | rg 'kind=network' | head -n1)"
test -n "$NAS_LINE"
NAS_ID="$(printf '%s\n' "$NAS_LINE" | tr ' ' '\n' | rg '^id=' | head -n1 | sed 's/^id=//')"
test -n "$NAS_ID"

NAS_ROOT="$FIXTURE/mnt/nas"
OPEN_OUT="$(
  printf 'exec locations.open {"id":"%s","pane":"left"}\nquery path left\nquery window left\n' "$NAS_ID" \
    | "$CLI" workspace --root "$FIXTURE/home" --drives-fixture "$DRIVES_JSON"
)"
printf '%s\n' "$OPEN_OUT"
printf '%s\n' "$OPEN_OUT" | rg -q "^path: ${NAS_ROOT}$"
printf '%s\n' "$OPEN_OUT" | rg -q "^${NAS_MARKER}$"
if printf '%s\n' "$OPEN_OUT" | rg -q "^${HOME_MARKER}$"; then
  echo "home marker must not appear after locations.open" >&2
  exit 1
fi

echo ASSISTED_NETWORK_E2E_OK
