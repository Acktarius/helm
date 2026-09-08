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
  destination in the [walkthrough](../../../design/workspace-refresh/SETTINGS-HELP-MOCKUPS.md).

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
