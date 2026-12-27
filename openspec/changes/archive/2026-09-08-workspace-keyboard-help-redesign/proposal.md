## Why

Keyboard Help currently exposes raw IDs and repeated categories in a long list,
making common actions and their shortcuts hard to scan. It also lacks a direct
path from learning a shortcut to customizing that exact command.

## What Changes

- Redesign Help around readable action names, all live bindings, fixed category
  navigation, shortcut search and a Without shortcuts filter.
- Move raw command ID/category into read-only details; retain complete registry
  coverage and forbid execution of file commands from Help rows.
- Distinguish loading, failed load with Retry, empty registry and no search matches.
- Add one-owner Help → Settings/Keymap → Help navigation that preserves filters,
  targets a stable command ID and reloads bindings after customization.
- Implement K01–K12, including Night, narrow layout and the contextual Keymap
  destination in the [walkthrough](../../../../design/workspace-refresh/SETTINGS-HELP-MOCKUPS.md).

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `desktop-discoverability`: revise complete-registry presentation and search;
  add stable categories, details, recovery and responsive reference behavior.
- `desktop-shell`: extend Help lifecycle to origin-aware focus restoration and
  single-owner transitions to/from Keymap without workspace-chord leakage.
- `desktop-config-ui`: support exact-command Keymap entry and contextual return
  while preserving existing capture, persistence, conflict and dismissal contracts.

## Impact

HelpOverlay/help projection and lifecycle, shell overlay state/routing,
SettingsOverlay/KeymapSection entry context, frontend and native-webview tests,
user help and design records. No separately authored command catalogue, core
command/category renames, new API fields, new preferences or dependencies.
Existing CLI/keymap round trips prove live stored bindings; all consumers remain
compatible. Core/API/CLI/TUI changes are required if implementation changes a
shared contract rather than only presenting it.

Depends on `workspace-settings-menu-redesign` completed and synced, which itself
follows the shell. Operations and networking are not prerequisites. Planning e2e:
notApplicable — artifacts only; implementation and visual approval remain pending.

## Implementation outcome

Implemented and archived 2026-09-08. The planning-time `notApplicable` above
covered that artifacts-only pass; the implementation ran the real loops.

**e2e: pass (Linux, packaged WebKit release binary).**
`e2e/keyboard-help-redesign.spec.ts` (6 tests) drives F1 → row details →
Customize this shortcut → exact Keymap command → rebind → Back, and reads the
changed binding back through `helm-cli keymap list` against the stores the
window writes, then restores the fixture binding. It also proves armed capture
takes a destructive command's chord without running it, that no Help row
executes file work, and that filters reset on an independent reopening.
`e2e/live-keymap-help.spec.ts` (3) and
`e2e/visual-keyboard-help-redesign.spec.ts` (1) also pass; the visual run
captured K01–K05 and K09–K12 plus neutral Dark, both System resolutions,
960×720, a short window and 200% text, with measured geometry and contrast in
`design/workspace-refresh/evidence/workspace-keyboard-help-redesign/comparison.json`.

**Recorded limits, not passes:** K06 (loading), K07 (failed query), K08 (empty
registry) and the missing-Keymap-target state have no supported runtime seam in
the shipped product; each is covered by `helpLoad.test.ts` / `keymap.test.ts`
and recorded as a limit in `comparison.json`. Enter-activation of a disclosure
is asserted structurally because the Tauri bridge dispatches untrusted key
events, for which WebKit runs no default action.

Frontend: 233 files / 2022 vitest tests pass, plus `tsc --noEmit` and the
contrast / row-motion / icon-clamp gates. No Rust changed, so no
package-scoped `cargo` run was required; `Query::Commands`, every command id
and the CLI/TUI contracts are untouched. No soak targets were run.

## Decision record

This change is recorded as ADR-0103 (docs/adr/0103-help-groups-registry-metadata-without-refiling-it.md)
and ADR-0104 (docs/adr/0104-one-shell-owned-context-for-dialog-handoffs.md).
