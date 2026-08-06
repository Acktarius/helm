# 0051. UI entry-point commands succeed as no-ops

- **Status**: Accepted
- **Date**: 2026-08-03
- **Updated**: 2026-08-04 — `panel.drive_menu` joined the entry-point no-op set
  (`phase-2b-ii-locations-menu`)
- **Updated**: 2026-08-05 — `ui.settings_open` joined the entry-point no-op set
  (`phase-7-ii-config-ui`)
- **Area**: helm-core / helm-desktop
- **Related**: openspec/changes/archive/2026-08-03-phase-2b-ii-overlays/,
  openspec/changes/phase-2b-ii-locations-menu/, openspec/changes/phase-7-ii-config-ui/,
  ADR-0017, ADR-0009

## Context

Default keymap binds `Ctrl+P`, `Alt+Down`, `Alt+F1`/`Alt+F2`, and related chords
to `palette.open` / `nav.history_list` / `panel.drive_menu`, but those ids were
permanently `CommandNotWired`. The desktop could not open discoverability chrome
without either inventing frontend-only fake commands or treating a failed execute
as success. P2 still requires the same command ids to dispatch through the
registry when driven from `helm-cli`.

## Decision

Wire `palette.open`, `nav.history_list`, `panel.drive_menu`, and
`ui.settings_open` as **successful no-op** registry handlers (`Ok(())`, no
workspace mutation). The desktop shell opens the matching overlay only after a
successful execute of that id. `panel.drive_menu` accepts `PaneArgs` (Alt+F1
left / Alt+F2 right); the shell lists locations via `Query::Locations` and
navigates with `locations.open`. When `hotlist.go` needs a name, open the
hotlist picker instead of the generic name prompt. `ui.settings_open` takes
`NoArgs` and has no default binding (palette-reachable only for
`phase-7-ii-config-ui`); the shell opens the Config UI overlay after a
successful execute, same shape as the other three.

## Alternatives considered

- **Leave `CommandNotWired`; open UI on chord alone** — rejected: splits
  chord path from execute path; palette confirm and CLI cannot share the
  same id semantics; tests that assert fail-closed for those ids become a
  permanent lie.
- **Core opens / owns UI** — rejected: violates ADR-0017 (shell renders,
  core decides).
- **Synthetic frontend-only command ids** — rejected: breaks P3 keymap
  identity and P2 headless drive of the same surface.

## Consequences

### Positive
- One execute id opens chrome in the shell and remains a documented no-op
  under `helm-cli`.
- Overlay routing can share one helper for chords and palette confirms.
- Alt+F1/F2 locations menu uses the same entry-point pattern as palette and
  history.

### Negative
- Headless `exec palette.open` / `nav.history_list` / `panel.drive_menu` /
  `ui.settings_open` reports success with no visible UI — must be documented
  as a UI entry-point, not a domain mutation.

### Neutral
- Fail-closed integration guards cover unknown or registered-but-unattached
  ids (registry unit coverage), not the entry-point no-ops.

## References

- Archive: `openspec/changes/archive/2026-08-03-phase-2b-ii-overlays/`
- Change: `openspec/changes/phase-2b-ii-locations-menu/`
- Change: `openspec/changes/phase-7-ii-config-ui/`
- Specs: `workspace-session`, `desktop-shell`, `desktop-overlays`, `desktop-config-ui`
