#!/usr/bin/env bash
set -euo pipefail

repo_root="$(CDPATH= cd -- "$(dirname -- "$0")/../../../.." && pwd)"
binary="${1:-$repo_root/target/debug/helm-cli}"
fixture="$repo_root/openspec/changes/add-drive-space-usage/fixtures/drives.json"

all_output="$($binary drives --drives-fixture "$fixture")"
network_output="$($binary drives --kind network --drives-fixture "$fixture")"

case "$all_output" in
  *"/fixture-system"*"12.0 GiB free of 256 GiB"*"/fixture-network"*"space unknown"*) ;;
  *)
    echo "unexpected drive capacity output:" >&2
    echo "$all_output" >&2
    exit 1
    ;;
esac

case "$network_output" in
  *"/fixture-network"*"space unknown"*) ;;
  *)
    echo "network filter lost its capacity row:" >&2
    echo "$network_output" >&2
    exit 1
    ;;
esac

case "$network_output" in
  *"/fixture-system"*)
    echo "network filter leaked the system drive" >&2
    exit 1
    ;;
esac

echo "$all_output"
echo "DRIVE_SPACE_CLI_OK"
