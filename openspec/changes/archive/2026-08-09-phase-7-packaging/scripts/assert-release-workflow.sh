#!/usr/bin/env bash
# Assert release.yml matches the release-workflow OpenSpec contract:
# tag + dispatch triggers, OS matrix, draft Release + soak reminder on tag,
# workflow-artifact dry-run on dispatch, optional signing skip path.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/../../../.." && pwd)"
WF="$ROOT/.github/workflows/release.yml"

if [[ ! -f "$WF" ]]; then
  echo "assert-release-workflow: missing $WF" >&2
  exit 1
fi

# Prefer yq if present; otherwise parse with a minimal Python YAML loader
# (PyYAML is common on CI/dev hosts; fall back to text checks only if needed).
if command -v yq >/dev/null 2>&1; then
  YAML_TOOL=yq
elif python3 -c 'import yaml' 2>/dev/null; then
  YAML_TOOL=python
else
  YAML_TOOL=text
fi

fail() {
  echo "assert-release-workflow: $*" >&2
  exit 1
}

# --- Triggers: push tags v*.*.* + workflow_dispatch ---
case "$YAML_TOOL" in
  yq)
    has_dispatch="$(yq -r '.on.workflow_dispatch != null' "$WF")"
    tags="$(yq -r '.on.push.tags | .[]?' "$WF" 2>/dev/null || true)"
    ;;
  python)
    eval "$(python3 - "$WF" <<'PY'
import sys, yaml
with open(sys.argv[1]) as f:
    doc = yaml.safe_load(f)
on = doc.get("on") or doc.get(True) or {}
# PyYAML may parse "on:" as True
if on is True:
    # re-read with Loader that keeps "on" — use full text key scan below
    on = {}
print(f'has_dispatch={"true" if "workflow_dispatch" in (on or {}) else "false"}')
tags = []
push = (on or {}).get("push") or {}
for t in push.get("tags") or []:
    tags.append(str(t))
print("tags_joined=" + "|".join(tags))
PY
)"
    tags="${tags_joined:-}"
    tags="${tags//|/$'\n'}"
    ;;
  text)
    has_dispatch=false
    grep -qE 'workflow_dispatch' "$WF" && has_dispatch=true
    tags="$(grep -E "['\"]v\\*\\.\\*\\.\\*['\"]|v\\*\\.\\*\\.\\*" "$WF" || true)"
    ;;
esac

# Text fallback always also checks raw content (robust to YAML "on" quirk).
grep -qE 'workflow_dispatch' "$WF" || fail "missing workflow_dispatch trigger"
grep -qE "v\\*\\.\\*\\.\\*" "$WF" || fail "missing push tag pattern v*.*.*"

# --- Matrix OS: ubuntu, windows, macos (any *-latest or versioned runners) ---
grep -qiE 'ubuntu' "$WF" || fail "matrix missing ubuntu runner"
grep -qiE 'windows' "$WF" || fail "matrix missing windows runner"
grep -qiE 'macos' "$WF" || fail "matrix missing macos runner"

# --- Tauri action wired for helm-desktop ---
grep -qE 'tauri-apps/tauri-action@' "$WF" || fail "missing tauri-apps/tauri-action"
grep -qE 'projectPath:[[:space:]]*apps/helm-desktop' "$WF" || \
  fail "tauri-action must set projectPath: apps/helm-desktop"

# --- Tag path: draft Release ---
grep -qE 'releaseDraft:[[:space:]]*true' "$WF" || \
  fail "tag path must set releaseDraft: true"

# --- Soak reminder without claiming Actions ran full soak ---
grep -qE 'docs/soak\.md' "$WF" || fail "release body must reference docs/soak.md"
# Forbid claiming the packaging workflow itself executed/verified full soak.
if grep -qiE 'Actions (ran|executed|verified|enforced).{0,40}(full.?profile )?soak|workflow.{0,30}(ran|verified).{0,20}soak' "$WF"; then
  fail "release body must not claim Actions ran/verified full soak"
fi

# --- Dispatch path: workflow artifacts, no Release creation ---
grep -qE 'uploadWorkflowArtifacts:[[:space:]]*true' "$WF" || \
  fail "dispatch path must set uploadWorkflowArtifacts: true"

# Dispatch must not always create a release: either a ref_type/tag guard, or
# separate steps that only pass tagName/releaseName on tags.
if ! grep -qE "github\.ref_type[[:space:]]*==[[:space:]]*'tag'|github\.ref_type[[:space:]]*!=[[:space:]]*'tag'|startsWith\(github\.ref,[[:space:]]*'refs/tags/'" "$WF"; then
  fail "must condition Release creation on tag vs workflow_dispatch (github.ref_type or refs/tags)"
fi

# uploadUpdaterJson should be false (no updater CDN JSON for this MVP).
grep -qE 'uploadUpdaterJson:[[:space:]]*false' "$WF" || \
  fail "uploadUpdaterJson must be false (no auto-update CDN)"

# --- Optional signing: secrets named in comments; skip-clean pattern ---
# Require documented secret names (comments or SECRETS.md sibling).
SECRETS_DOC="$ROOT/openspec/changes/phase-7-packaging/SECRETS.md"
if [[ ! -f "$SECRETS_DOC" ]]; then
  fail "missing $SECRETS_DOC (short secrets list for task 3.1 to promote)"
fi
for name in \
  APPLE_CERTIFICATE \
  APPLE_CERTIFICATE_PASSWORD \
  APPLE_ID \
  APPLE_APP_SPECIFIC_PASSWORD \
  APPLE_TEAM_ID \
  APPLE_SIGNING_IDENTITY \
  WINDOWS_CERTIFICATE \
  WINDOWS_CERTIFICATE_PASSWORD
do
  grep -q "$name" "$WF" || fail "workflow must document secret name $name (comment or env)"
  grep -q "$name" "$SECRETS_DOC" || fail "SECRETS.md must list $name"
done

# Skip-clean: must not use `secrets.X` in a required `if:` that fails the job
# when absent; look for a comment or pattern indicating optional/empty skip.
if ! grep -qiE 'optional|unsigned|skip.*(sign|secret)|absent|missing.*secret' "$WF"; then
  fail "workflow must note that missing signing secrets skip cleanly (unsigned path)"
fi

# Omit-empty contract: unset GitHub secrets resolve to "" when referenced in a
# step `env:` block. Passing empty APPLE_CERTIFICATE / WINDOWS_CERTIFICATE to
# tauri-action makes it attempt cert import and fail (esp. macOS). Require an
# export-when-nonempty step that writes to GITHUB_ENV, and forbid those secret
# expressions in tauri-action step env blocks.
if ! grep -qiE 'Export optional signing|optional signing env' "$WF"; then
  fail "missing 'Export optional signing' (or similarly named) step before tauri-action"
fi
# windows-latest defaults to PowerShell; bash heredoc / [ -n ] / GITHUB_ENV
# export must force shell: bash on that step.
if ! awk '
  BEGIN { hit=0 }
  /Export optional signing|optional signing env/ { hit=1; next }
  hit && /^[[:space:]]*- name:/ { exit 1 }
  hit && /shell:[[:space:]]*bash/ { found=1; exit 0 }
  END { exit !found }
' "$WF"; then
  fail "Export optional signing env step must set shell: bash (required on windows-latest)"
fi
grep -q 'GITHUB_ENV' "$WF" || \
  fail "signing export step must write non-empty secrets to GITHUB_ENV"
# Non-empty guard: bash -n test or equivalent before appending to GITHUB_ENV.
if ! grep -qE '\[[[:space:]]*-n[[:space:]]+"\$' "$WF"; then
  fail "signing export must check secrets are non-empty (-n) before GITHUB_ENV"
fi

# Fail if any tauri-action step's env still injects APPLE_CERTIFICATE /
# WINDOWS_CERTIFICATE from secrets (empty-string trap). The export step may
# read secrets into its own env; that is fine — only tauri-action is forbidden.
bad_tauri_env="$(
  awk '
    function flush(    n, i, line) {
      if (buf == "") return
      if (buf ~ /tauri-apps\/tauri-action/ &&
          buf ~ /(APPLE_CERTIFICATE|WINDOWS_CERTIFICATE):[[:space:]]*\$\{\{[[:space:]]*secrets\./) {
        n = split(buf, lines, "\n")
        for (i = 1; i <= n; i++) {
          line = lines[i]
          if (line ~ /(APPLE_CERTIFICATE|WINDOWS_CERTIFICATE):[[:space:]]*\$\{\{[[:space:]]*secrets\./)
            print start_nr + i - 1 ": " line
        }
      }
      buf = ""
    }
    /^[[:space:]]*- name:/ {
      flush()
      buf = $0 "\n"
      start_nr = NR
      next
    }
    {
      if (buf == "") { buf = $0 "\n"; start_nr = NR; next }
      buf = buf $0 "\n"
    }
    END { flush() }
  ' "$WF"
)"
if [[ -n "$bad_tauri_env" ]]; then
  fail "tauri-action env must not set APPLE_CERTIFICATE/WINDOWS_CERTIFICATE from secrets (omit-empty via GITHUB_ENV only). Found:
$bad_tauri_env"
fi

# Linux AppImage host workaround documented in brief.
grep -qE 'APPIMAGELAUNCHER_DISABLE' "$WF" || \
  fail "Linux job must set APPIMAGELAUNCHER_DISABLE=1 for AppImage builds"

# contents: write for Releases
grep -qE 'contents:[[:space:]]*write' "$WF" || \
  fail "permissions must include contents: write"

echo "RELEASE_WORKFLOW_OK"
