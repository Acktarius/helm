#!/usr/bin/env bash
# Product loop: mDNS discover with FakeDiscovery fixture — SMB + SFTP
# candidates printed; locations.list unchanged. No live multicast (CI-safe).
set -euo pipefail

REPO_ROOT="$(git -C "$(dirname "${BASH_SOURCE[0]}")" rev-parse --show-toplevel)"
cd "$REPO_ROOT"

cargo build --release -p helm-cli
TARGET_DIR="${CARGO_TARGET_DIR:-${REPO_ROOT}/target}"
CLI="${TARGET_DIR}/release/helm-cli"
test -x "$CLI"

FIXTURE="${REPO_ROOT}/target/e2e-mdns-discovery"
rm -rf "$FIXTURE"
mkdir -p "$FIXTURE/home" "$FIXTURE/mnt/nas"

printf 'home-bytes' > "$FIXTURE/home/marker-home.txt"
printf 'nas-bytes' > "$FIXTURE/mnt/nas/marker-nas.txt"

DRIVES_JSON="${FIXTURE}/drives.json"
DISCOVERY_JSON="${FIXTURE}/discovery.json"

# Fixture values are written here and asserted by grepping the same strings —
# never typed from a brief alone.
SMB_INSTANCE="office-nas"
SMB_HOST="nas.lan.local."
SMB_PORT=445
SFTP_INSTANCE="dev-box"
SFTP_HOST="dev.lan.local."
SFTP_PORT=22
SMB_TYPE="_smb._tcp.local."
SFTP_TYPE="_sftp-ssh._tcp.local."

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

python3 - "$DISCOVERY_JSON" \
  "$SMB_INSTANCE" "$SMB_TYPE" "$SMB_HOST" "$SMB_PORT" \
  "$SFTP_INSTANCE" "$SFTP_TYPE" "$SFTP_HOST" "$SFTP_PORT" <<'PY'
import json
import sys

path, smb_inst, smb_ty, smb_host, smb_port, sftp_inst, sftp_ty, sftp_host, sftp_port = sys.argv[1:]
payload = {
    "services": [
        {
            "instance_name": smb_inst,
            "service_type": smb_ty,
            "host": smb_host,
            "port": int(smb_port),
        },
        {
            "instance_name": sftp_inst,
            "service_type": sftp_ty,
            "host": sftp_host,
            "port": int(sftp_port),
        },
    ]
}
with open(path, "w", encoding="utf-8") as fh:
    json.dump(payload, fh, indent=2)
    fh.write("\n")
print("DISCOVERY_FIXTURE_OK", flush=True)
PY

LOCATIONS_BEFORE="$(
  printf 'query locations\n' \
    | "$CLI" workspace --root "$FIXTURE/home" --drives-fixture "$DRIVES_JSON"
)"
printf '%s\n' "$LOCATIONS_BEFORE"
printf '%s\n' "$LOCATIONS_BEFORE" | rg -q 'kind=network'
printf '%s\n' "$LOCATIONS_BEFORE" | rg -q 'label=nas'

DISCOVER_OUT="$(
  "$CLI" discover \
    --discovery-fixture "$DISCOVERY_JSON" \
    --drives-fixture "$DRIVES_JSON" \
    --timeout-ms 1
)"
printf '%s\n' "$DISCOVER_OUT"
printf '%s\n' "$DISCOVER_OUT" | rg -q "kind=smb"
printf '%s\n' "$DISCOVER_OUT" | rg -q "kind=sftp"
printf '%s\n' "$DISCOVER_OUT" | rg -q "instance=${SMB_INSTANCE}"
printf '%s\n' "$DISCOVER_OUT" | rg -q "host=${SMB_HOST}"
printf '%s\n' "$DISCOVER_OUT" | rg -q "port=${SMB_PORT}"
printf '%s\n' "$DISCOVER_OUT" | rg -q "instance=${SFTP_INSTANCE}"
printf '%s\n' "$DISCOVER_OUT" | rg -q "host=${SFTP_HOST}"
printf '%s\n' "$DISCOVER_OUT" | rg -q "port=${SFTP_PORT}"
if printf '%s\n' "$DISCOVER_OUT" | rg -q 'loc:sftp'; then
  echo "discover must not auto-register sftp locations" >&2
  exit 1
fi

LOCATIONS_AFTER="$(
  printf 'query locations\n' \
    | "$CLI" workspace --root "$FIXTURE/home" --drives-fixture "$DRIVES_JSON"
)"
printf '%s\n' "$LOCATIONS_AFTER"
if [[ "$LOCATIONS_BEFORE" != "$LOCATIONS_AFTER" ]]; then
  echo "locations.list changed after discover alone" >&2
  exit 1
fi
if printf '%s\n' "$LOCATIONS_AFTER" | rg -q 'kind=remote'; then
  echo "discover must not create remote locations" >&2
  exit 1
fi

echo MDNS_DISCOVERY_E2E_OK
