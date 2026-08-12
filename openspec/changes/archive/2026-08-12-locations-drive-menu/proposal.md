# locations-drive-menu

## Why

Each pane renders an always-on locations strip below the breadcrumbs. In
practice it is a cluttered, horizontally overflowing row of mount paths and
repeated "Available / Open" copy that costs a full row of vertical space per
pane — and it duplicates the locations overlay that `panel.drive_menu`
(Alt+F1/F2) already opens. The overlay, meanwhile, has no mouse entry point and
lists only `Query::Locations`, so saved connections (the connect action) are
invisible to keyboard users. Two half-surfaces for one job.

## What Changes

- Remove the inline locations strip from the file panel, its registry-refresh
  plumbing (`locationRevision`, `onLocationMutation`, `activateLocation`,
  `refreshLocations`, `publishLocations`, `failLocations`), and its CSS.
- Add one compact drive-menu button per pane, anchored in the pane chrome next
  to the provider identity. Clicking it runs the same `panel.drive_menu`
  execute → shell routing path the Alt+F1/F2 chord uses, opening the locations
  overlay targeted at that pane. This is the first mouse entry point to the
  overlay.
- Rework the locations overlay into an anchored dropdown positioned under the
  invoking pane's chrome (non-modal, Esc / click-outside dismiss), instead of a
  centered modal detached from the pane it navigates.
- The dropdown merges Locations **and** saved connections through the existing
  `composeLocationStrip` composer (dedup by `location_id`, mounted preferred,
  action from mounted/connected facts — the availability-honesty contract moves
  here unchanged), grouped into System / Local / Network / Connections
  sections, with type-ahead filtering and per-row Open / Connect / Connected
  actions.
- Confirming a row dispatches `locations.open` or `connections.connect` through
  the workspace-wide gateway and reports the executed command id to the shell
  so registry-dependent surfaces refresh.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `desktop-discoverability`: the availability-honesty contract moves from an
  always-on strip to an on-demand, pane-anchored locations menu with a visible
  per-pane trigger.

## Impact

Frontend-only: `apps/helm-desktop/frontend` panel chrome, locations overlay,
styles, and tests (unit, wiring audit, Playwright). No core, API, or keymap
changes — `panel.drive_menu`, `locations.open`, `connections.connect`, and the
Locations/Connections queries already exist and keep their contracts. The
e2e `live-pane-chrome` spec drives the menu instead of the strip.

## Decision record

No ADR — non-architectural change
