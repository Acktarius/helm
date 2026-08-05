#!/usr/bin/env bash
# Product loop: phase-7-i-config-surface — the whole change, driven through
# the REAL compiled `helm-cli` binary as separate process invocations, never
# in-process helpers:
#
#   rebind a chord -> resolve it -> restart (a separate process) -> resolve
#   it again -> switch preset -> reset -> resolve
#
# plus a refused and a confirmed permanent delete through the real
# `[safety] confirm_permanent_delete` gate (tasks 7.1/7.2/8.1-8.3).
#
# Isolation: every settings/keymap/connections/session store and the queue
# path used below lives under a temp WORKDIR. Nothing here reads or writes
# the developer's real `~/.local/share/helm/` — an earlier bug in this very
# change was tests silently reading the machine's real settings.toml, and a
# reviewer caught the e2e harness doing the same; every `helm-cli` call below
# passes `--settings-store`/`--keymap-store`/`--connections-store`/
# `--session-store` explicitly, plus `--no-auto-reconnect`, so there is no
# path back to that bug.
#
# Every "shipped default" value is MEASURED at runtime via a real `keymap
# resolve` call against a fresh (nonexistent) store, never hardcoded — the
# shipped map is free to change which command a chord reaches without
# invalidating this script.
set -euo pipefail

REPO_ROOT="$(git -C "$(dirname "${BASH_SOURCE[0]}")" rev-parse --show-toplevel)"
cd "$REPO_ROOT"
test -f Cargo.toml

cargo build -p helm-cli
TARGET_DIR="${CARGO_TARGET_DIR:-${REPO_ROOT}/target}"
CLI="${TARGET_DIR}/debug/helm-cli"
test -x "$CLI"

WORKDIR="${REPO_ROOT}/target/e2e-config-surface"
rm -rf "$WORKDIR"
mkdir -p "$WORKDIR/refuse-delete" "$WORKDIR/confirm-delete"

SETTINGS="$WORKDIR/settings.toml"
KEYMAP="$WORKDIR/keymap.toml"

fail() {
  echo "CONFIG_SURFACE_E2E FAILED: $1" >&2
  if [ -n "${2:-}" ] && [ -f "${2:-}" ]; then
    echo "--- output ---" >&2
    cat "$2" >&2
  fi
  exit 1
}

# Resolve `chord` against $SETTINGS/$KEYMAP (as they stand at call time) via a
# fresh `helm-cli keymap resolve` process, and print the trimmed stdout line.
resolve() {
  local chord="$1"
  local err="$WORKDIR/resolve.err"
  local out
  out="$("$CLI" keymap resolve "$chord" \
    --settings-store "$SETTINGS" --keymap-store "$KEYMAP" 2>"$err")" \
    || fail "keymap resolve '$chord' must succeed" "$err"
  printf '%s' "$out"
}

# --------------------------------------------------------------------------
# Step 1: rebind -> resolve -> restart -> resolve
# --------------------------------------------------------------------------

# Two chords the shipped default map binds to DIFFERENT commands (the same
# pair `apps/helm-cli/tests/keymap_admin.rs` uses, for the same reason:
# CHORD_B must be bare-chord-dispatchable, since the override this script
# writes is a bare chord and `RebindKey` refuses a command that needs
# arguments a bare chord cannot supply).
CHORD_A="Ctrl+PgUp"
CHORD_B="F3"

original_a="$(resolve "$CHORD_A")"
original_b="$(resolve "$CHORD_B")"
[ "$original_a" != "no binding" ] || fail "$CHORD_A must have a real shipped default for this loop to be meaningful"
[ "$original_b" != "no binding" ] || fail "$CHORD_B must have a real shipped default for this loop to be meaningful"
[ "$original_a" != "$original_b" ] \
  || fail "$CHORD_A and $CHORD_B must resolve to DIFFERENT shipped commands, or a real rebind cannot be told apart from a no-op"

SET_OUT="$WORKDIR/set.out"
SET_ERR="$WORKDIR/set.err"
"$CLI" keymap set "$CHORD_A" "$original_b" \
  --settings-store "$SETTINGS" --keymap-store "$KEYMAP" \
  >"$SET_OUT" 2>"$SET_ERR" || fail "keymap set $CHORD_A $original_b must succeed" "$SET_ERR"
rg -qF "$original_a" "$SET_OUT" \
  || fail "rebinding $CHORD_A away from its shipped binding must report '$original_a' as displaced" "$SET_OUT"

# Runtime integrity: the write must have actually reached keymap.toml.
rg -qF "$original_b" "$KEYMAP" || fail "keymap.toml must persist the new command id '$original_b'"
rg -qF "$CHORD_A" "$KEYMAP" || fail "keymap.toml must persist the rebound chord $CHORD_A"

# Resolve it — a fresh `helm-cli` process reading the file just written.
after_rebind="$(resolve "$CHORD_A")"
[ "$after_rebind" = "$original_b" ] \
  || fail "resolving $CHORD_A right after the rebind must yield $original_b, got $after_rebind"

# Restart (a separate process) -> resolve it again. This is the load-bearing
# step: it is a SECOND, wholly independent `helm-cli` invocation — no shared
# memory, no daemon, nothing carried over except $KEYMAP on disk — reading
# the same file again from cold. Only a real on-disk override survives that;
# an in-memory-only implementation could still have passed the check above.
after_restart="$(resolve "$CHORD_A")"
[ "$after_restart" = "$original_b" ] \
  || fail "resolving $CHORD_A from a fresh helm-cli process after 'restart' must still yield $original_b (the override must persist to disk), got $after_restart"

# --------------------------------------------------------------------------
# Step 2: switch preset -> reset -> resolve
# --------------------------------------------------------------------------

# `vanilla-tc` overlays Ctrl+P -> file.copy_path (see
# crates/helm-core/src/keymap/vanilla-tc.toml) and leaves Ctrl+PgUp
# untouched, so CHORD_A's user override must still win under the new preset
# — proving preset and user-override layers compose rather than one
# replacing the other.
PROBE_CHORD="Ctrl+P"
before_preset="$(resolve "$PROBE_CHORD")"

PRESET_ERR="$WORKDIR/preset.err"
"$CLI" keymap preset vanilla-tc --settings-store "$SETTINGS" \
  >"$WORKDIR/preset.out" 2>"$PRESET_ERR" || fail "keymap preset vanilla-tc must succeed" "$PRESET_ERR"
rg -qF "vanilla-tc" "$SETTINGS" || fail "settings.toml must persist the selected preset"

after_preset="$(resolve "$PROBE_CHORD")"
[ "$after_preset" != "$before_preset" ] \
  || fail "$PROBE_CHORD must resolve differently once vanilla-tc is selected (before=$before_preset after=$after_preset)"

# The preset's own shipped data file is the ground truth for what it binds
# $PROBE_CHORD to — read from there rather than hardcoding the command id, so
# this assertion tracks the preset data instead of assuming today's content.
VANILLA_TC_TOML="crates/helm-core/src/keymap/vanilla-tc.toml"
test -f "$VANILLA_TC_TOML" || fail "$VANILLA_TC_TOML must exist to derive the expected vanilla-tc binding"
expected_preset_command="$(grep -A1 -F 'chord = "Ctrl+P"' "$VANILLA_TC_TOML" | tail -1 | sed -E 's/^command = "([^"]+)"$/\1/')"
[ -n "$expected_preset_command" ] || fail "could not derive vanilla-tc's Ctrl+P binding from $VANILLA_TC_TOML"
[ "$after_preset" = "$expected_preset_command" ] \
  || fail "under vanilla-tc, $PROBE_CHORD must resolve to '$expected_preset_command' (per $VANILLA_TC_TOML), got $after_preset"

# CHORD_A's user override must still be intact under the new preset.
after_preset_chord_a="$(resolve "$CHORD_A")"
[ "$after_preset_chord_a" = "$original_b" ] \
  || fail "the $CHORD_A user override must survive a preset switch, got $after_preset_chord_a"

# Reset CHORD_A's override — it goes back to whatever the (now vanilla-tc)
# preset and shipped default beneath it supply.
RESET_ERR="$WORKDIR/reset.err"
"$CLI" keymap reset --chord "$CHORD_A" --keymap-store "$KEYMAP" \
  >"$WORKDIR/reset.out" 2>"$RESET_ERR" || fail "keymap reset --chord $CHORD_A must succeed" "$RESET_ERR"

if rg -qF "$CHORD_A" "$KEYMAP" 2>/dev/null; then
  fail "resetting $CHORD_A's override must remove it from keymap.toml"
fi

# Resolve: back to the MEASURED shipped default, never a hardcoded id.
# vanilla-tc does not touch Ctrl+PgUp, so the pre-rebind measurement
# ($original_a, taken under helm-default) is still the right expectation.
after_reset="$(resolve "$CHORD_A")"
[ "$after_reset" = "$original_a" ] \
  || fail "resolving $CHORD_A after reset must return to the shipped default $original_a, got $after_reset"

# And the preset selection itself must be undisturbed by resetting a
# keymap.toml override — Ctrl+P still resolves through vanilla-tc.
after_reset_probe="$(resolve "$PROBE_CHORD")"
[ "$after_reset_probe" = "$after_preset" ] \
  || fail "resetting $CHORD_A must not disturb the vanilla-tc preset's $PROBE_CHORD binding, got $after_reset_probe"

# --------------------------------------------------------------------------
# Step 3: permanent delete — refused, then confirmed
# --------------------------------------------------------------------------
#
# `file.delete_permanent`'s `confirmed` argument (tasks 7.1/7.2) is gated by
# `[safety] confirm_permanent_delete`. Set explicitly to `true` here (rather
# than relying on it being the shipped default) so the two assertions below
# are really about the setting, not an accident of what ships today.
DELETE_SETTINGS="$WORKDIR/delete-settings.toml"
SETTINGS_SET_ERR="$WORKDIR/delete-settings-set.err"
"$CLI" settings --store "$DELETE_SETTINGS" set safety.confirm_permanent_delete true \
  >"$WORKDIR/delete-settings-set.out" 2>"$SETTINGS_SET_ERR" \
  || fail "settings set safety.confirm_permanent_delete true must succeed" "$SETTINGS_SET_ERR"
rg -qF "confirm_permanent_delete = true" "$DELETE_SETTINGS" \
  || fail "delete-settings.toml must persist confirm_permanent_delete = true"

# --- refused: no `confirmed` argument, file must stay exactly as it was ---
REFUSE_DIR="$WORKDIR/refuse-delete"
printf 'keep me\n' >"$REFUSE_DIR/keep.txt"

REFUSE_ERR="$WORKDIR/refuse.err"
if printf 'exec cursor.to {"index":0}\nexec file.delete_permanent\n' | "$CLI" workspace \
  --root "$REFUSE_DIR" \
  --settings-store "$DELETE_SETTINGS" \
  --session-store "$WORKDIR/refuse-session.toml" \
  --connections-store "$WORKDIR/refuse-connections.toml" \
  --no-auto-reconnect \
  >"$WORKDIR/refuse.out" 2>"$REFUSE_ERR"; then
  fail "an unconfirmed file.delete_permanent must be refused (the session exited 0 instead)" "$REFUSE_ERR"
fi
rg -q "requires confirmation" "$REFUSE_ERR" \
  || fail "the refusal must name the ConfirmationRequired reason" "$REFUSE_ERR"

[ -f "$REFUSE_DIR/keep.txt" ] || fail "an unconfirmed permanent delete must leave the file on disk"
[ "$(cat "$REFUSE_DIR/keep.txt")" = "keep me" ] \
  || fail "the file must be byte-identical after a refused delete, not merely present"

# --- confirmed: `confirmed:true`, file must be gone ------------------------
CONFIRM_DIR="$WORKDIR/confirm-delete"
printf 'bye\n' >"$CONFIRM_DIR/gone.txt"

CONFIRM_ERR="$WORKDIR/confirm.err"
printf 'exec cursor.to {"index":0}\nexec file.delete_permanent {"confirmed":true}\n' | "$CLI" workspace \
  --root "$CONFIRM_DIR" \
  --settings-store "$DELETE_SETTINGS" \
  --session-store "$WORKDIR/confirm-session.toml" \
  --connections-store "$WORKDIR/confirm-connections.toml" \
  --no-auto-reconnect \
  >"$WORKDIR/confirm.out" 2>"$CONFIRM_ERR" \
  || fail "a confirmed file.delete_permanent must succeed" "$CONFIRM_ERR"

[ ! -e "$CONFIRM_DIR/gone.txt" ] || fail "a confirmed permanent delete must remove the file from disk"

echo CONFIG_SURFACE_E2E_OK
