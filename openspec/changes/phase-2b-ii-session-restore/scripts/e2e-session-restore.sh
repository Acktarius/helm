#!/usr/bin/env bash
# Product loop: phase-2b-ii-session-restore — mutate workspace state against an
# injectable session.toml, flush, reopen, assert domain restore, print
# SESSION_RESTORE_OK. Implemented fully in task 4.2; this stub keeps e2e.json
# authored during plan (forge integrity). Until then, exit non-zero.
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../../../.." && pwd)"
cd "$REPO_ROOT"
test -f Cargo.toml

echo "e2e-session-restore: pending implementation (task 4.2)" >&2
exit 1
