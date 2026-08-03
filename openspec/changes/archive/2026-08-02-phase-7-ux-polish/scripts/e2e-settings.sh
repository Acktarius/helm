#!/usr/bin/env bash
# Product loop: helm-cli settings set → show → file-on-disk assertions
# (settings-store spec, "Settings are drivable headless"). Offline — a temp
# --settings-store path, so the real user data dir is never touched.
# Asserts domain side effects (the TOML on disk), not mere exit 0.
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../../../.." && pwd)"
cd "$REPO_ROOT"
test -f Cargo.toml

cargo build -p helm-cli
TARGET_DIR="${CARGO_TARGET_DIR:-${REPO_ROOT}/target}"
CLI="${TARGET_DIR}/debug/helm-cli"
test -x "$CLI"

WORKDIR="${REPO_ROOT}/target/e2e-settings"
rm -rf "$WORKDIR"
mkdir -p "$WORKDIR"
SETTINGS="${WORKDIR}/settings.toml"

# --- show on a missing file: schema defaults, and no file is created ---
SHOW_OUT="${WORKDIR}/show-defaults.out"
"$CLI" settings --store "$SETTINGS" >"$SHOW_OUT" 2>&1 || {
  echo "settings show (defaults) failed:" >&2
  cat "$SHOW_OUT" >&2
  exit 1
}
rg -q 'ui\.theme=system' "$SHOW_OUT"
rg -q 'ui\.first_run_seen=false' "$SHOW_OUT"
test ! -e "$SETTINGS"

# --- set ui.theme → show reads it back → file on disk contains it ---
SET_OUT="${WORKDIR}/set-theme.out"
"$CLI" settings --store "$SETTINGS" set ui.theme night-helm >"$SET_OUT" 2>&1 || {
  echo "settings set ui.theme failed:" >&2
  cat "$SET_OUT" >&2
  exit 1
}
rg -q 'ui\.theme=night-helm' "$SET_OUT"

SHOW_OUT2="${WORKDIR}/show-theme.out"
"$CLI" settings --store "$SETTINGS" >"$SHOW_OUT2" 2>&1
rg -q 'ui\.theme=night-helm' "$SHOW_OUT2"
rg -q 'ui\.first_run_seen=false' "$SHOW_OUT2"
rg -q 'theme = "night-helm"' "$SETTINGS"

# --- set ui.first_run_seen → show + file on disk ---
"$CLI" settings --store "$SETTINGS" set ui.first_run_seen true >"$WORKDIR/set-flag.out" 2>&1 || {
  echo "settings set ui.first_run_seen failed:" >&2
  cat "$WORKDIR/set-flag.out" >&2
  exit 1
}
rg -q 'first_run_seen = true' "$SETTINGS"
SHOW_OUT3="${WORKDIR}/show-flag.out"
"$CLI" settings --store "$SETTINGS" >"$SHOW_OUT3" 2>&1
rg -q 'ui\.first_run_seen=true' "$SHOW_OUT3"

# --- unknown field: refused, names the valid fields, file untouched ---
BEFORE="$(cat "$SETTINGS")"
ERR_OUT="${WORKDIR}/unknown-field.err"
if "$CLI" settings --store "$SETTINGS" set ui.language en >"$WORKDIR/unknown-field.out" 2>"$ERR_OUT"; then
  echo "settings set with an unknown field must fail" >&2
  exit 1
fi
rg -q 'ui\.language' "$ERR_OUT"
rg -q 'ui\.theme' "$ERR_OUT"
rg -q 'ui\.first_run_seen' "$ERR_OUT"
test "$(cat "$SETTINGS")" = "$BEFORE"

# --- invalid theme: typed refusal, stored settings untouched ---
ERR_OUT2="${WORKDIR}/bad-theme.err"
if "$CLI" settings --store "$SETTINGS" set ui.theme neon >"$WORKDIR/bad-theme.out" 2>"$ERR_OUT2"; then
  echo "settings set with an invalid theme must fail" >&2
  exit 1
fi
rg -q 'SettingsUnknownTheme' "$ERR_OUT2"
test "$(cat "$SETTINGS")" = "$BEFORE"

# --- strict boolean: non-true/false refused ---
if "$CLI" settings --store "$SETTINGS" set ui.first_run_seen yes >"$WORKDIR/bad-bool.out" 2>"$WORKDIR/bad-bool.err"; then
  echo "settings set ui.first_run_seen with a non-boolean must fail" >&2
  exit 1
fi
test "$(cat "$SETTINGS")" = "$BEFORE"

echo SETTINGS_E2E_OK
