#!/usr/bin/env bash
# Assert docs/soak.md matches the soak-release-gate MODIFIED contract:
# release rule is a human process gate; packaging CI (release.yml) does not
# re-run or mechanically enforce full-profile soak.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/../../../.." && pwd)"
SOAK="$ROOT/docs/soak.md"

if [[ ! -f "$SOAK" ]]; then
  echo "assert-soak-docs: missing $SOAK" >&2
  exit 1
fi

fail() {
  echo "assert-soak-docs: $*" >&2
  exit 1
}

# Must describe a human process gate before cutting the tag.
grep -qiE 'human process gate|process gate' "$SOAK" || \
  fail "release rule must state a human process gate before cutting the tag"

# Must require full-profile soak on reference hardware.
grep -qE 'soak all --profile full --check' "$SOAK" || \
  fail "release rule must require helm-cli soak all --profile full --check"
grep -qiE 'reference hardware' "$SOAK" || \
  fail "release rule must mention reference hardware"

# Must make clear packaging / release CI does not substitute for soak.
grep -qiE 'packaging|release\.yml|GitHub Actions' "$SOAK" || \
  fail "release rule must mention packaging CI / release.yml / GitHub Actions"

# Allow optional markdown emphasis around "not" (e.g. does **not** replace).
if ! grep -qiE \
  'does[[:space:]]+(\*\*)?not(\*\*)?[[:space:]]+(re-?run|enforce|replace|substitute)|do[[:space:]]+(\*\*)?not(\*\*)?[[:space:]]+(re-?run|enforce|replace|substitute)|SHALL[[:space:]]+NOT|(\*\*)?not(\*\*)?[[:space:]]+(required to|mechanically)|do[[:space:]]+(\*\*)?not(\*\*)?[[:space:]]+replace' \
  "$SOAK"
then
  fail "must state that packaging CI does not enforce/replace full soak"
fi

# Forbid the old lie: workflow mechanically refuses the tag / consumes soak exit.
if grep -qiE \
  'release workflow consumes the exit code|refuses to cut the tag|Actions .{0,40}(enforce|refuse).{0,40}(tag|soak)' \
  "$SOAK"
then
  fail "soak.md must not claim packaging workflow mechanically refuses tags or enforces soak"
fi

echo "SOAK_DOCS_OK"
