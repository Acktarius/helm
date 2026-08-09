#!/usr/bin/env bash
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/../../../.." && pwd)"
fail() { echo "assert-user-docs-index: $*" >&2; exit 1; }
grep -q 'user-guide.md' "$ROOT/docs/AGENT-INDEX.md" || fail "AGENT-INDEX missing user-guide.md"
grep -q 'tc-migration.md' "$ROOT/docs/AGENT-INDEX.md" || fail "AGENT-INDEX missing tc-migration.md"
grep -qiE 'user-guide\.md|tc-migration\.md' "$ROOT/docs/running-helm.md" || \
  fail "running-helm.md must point to end-user docs"
grep -qiE 'Shipped.*[Dd]ocs|Docs.*[Ss]hipped|user-guide' "$ROOT/docs/MVP-PLAN.md" || \
  fail "MVP-PLAN Docs bullet should reflect shipped user docs"
echo USER_DOCS_INDEX_OK
