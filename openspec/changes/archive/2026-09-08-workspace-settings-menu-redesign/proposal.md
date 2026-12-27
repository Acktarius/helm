## Why

The Settings menu is a cramped list of equally weighted commands, and Cycle Theme
hides both the current selection and the next theme. The workspace-refresh
extension calls for a readable menu with explicit choices and honest save states.

## What Changes

- Replace the toolbar Settings dropdown with an anchored, keyboard-operable
  popover grouping Open Settings, Keyboard Help and four explicit theme choices.
- Retain existing theme IDs, typed persistence, live command titles/bindings and
  the shared overlay route; keep `ui.theme_cycle` available elsewhere.
- Add theme read/loading, saving, failure and retry states, including late failures
  after dismissal; keep focus distinct from saved selection.
- Cover Daylight/Night and narrow layouts with S01–S07 from the
  [mockup walkthrough](../../../../design/workspace-refresh/SETTINGS-HELP-MOCKUPS.md).

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `desktop-discoverability`: replace the current three-command menu roster with
  grouped routed actions and explicit themes; define popover keyboard/viewport behavior.
- `desktop-config-ui`: share the stored theme selection and truthful read/write
  state between the menu and Appearance without divergent settings state.

## Impact

Desktop toolbar/menu model, overlay routing, Appearance/theme controller and
existing settings-error handling; frontend unit and real-webview tests; user
help and workspace-refresh delivery records. No new dependencies, theme IDs,
config migration or API schema changes are planned. Core remains responsible for
settings writes; existing CLI theme round trips prove the stored side effect.

Depends on `workspace-shell-redesign` completing and syncing its relocated-menu
requirements. Does not depend on operations/network changes. This change owns
S01–S07; `workspace-keyboard-help-redesign` owns K01–K12 and follows it to avoid
concurrent edits to routing and focus handling. Planning e2e: notApplicable —
artifacts only, implementation pending. New images retain proposed status.

## Decision record

No ADR — non-architectural change

