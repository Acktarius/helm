# 0051. UI entry-point commands succeed as no-ops

- **Status**: Accepted
- **Date**: 2026-08-03
- **Area**: helm-core / helm-desktop
- **Related**: openspec/changes/archive/2026-08-03-phase-2b-ii-overlays/, ADR-0017, ADR-0009

## Context

Default keymap binds `Ctrl+P`, `Alt+Down`, and related chords to
`palette.open` / `nav.history_list`, but those ids were permanently
`CommandNotWired`. The desktop could not open discoverability chrome without
either inventing frontend-only fake commands or treating a failed execute as
success. P2 still requires the same command ids to dispatch through the
registry when driven from `helm-cli`.

## Decision

Wire `palette.open` and `nav.history_list` as **successful no-op** registry
handlers (`Ok(())`, no workspace mutation). The desktop shell opens the
matching overlay only after a successful execute of that id. Keep
`panel.drive_menu` intentionally unwired until a locations menu ships.
When `hotlist.go` needs a name, open the hotlist picker instead of the
generic name prompt.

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

### Negative
- Headless `exec palette.open` reports success with no visible UI — must be
  documented as a UI entry-point, not a domain mutation.

### Neutral
- Fail-closed integration guards must target a still-unwired id
  (`panel.drive_menu`), not the entry-point no-ops.

## References

- Archive: `openspec/changes/archive/2026-08-03-phase-2b-ii-overlays/`
- Specs: `workspace-session`, `desktop-shell`, `desktop-overlays`
