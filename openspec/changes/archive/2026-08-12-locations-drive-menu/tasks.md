# Tasks

## 1. Pane chrome drive-menu button

- [x] 1.1 Add a pane-labelled drive-menu button to the pane chrome (next to provider identity), wired through the workspace gateway: `panel.drive_menu` execute for the pane, then the shell's existing executed-command routing opens the locations overlay for that pane. Add a stable `pane-<side>-drive-menu` test hook.

## 2. Anchored locations dropdown

- [x] 2.1 Rework the locations overlay into a non-modal dropdown anchored under the invoking pane's chrome; Esc and click-outside dismiss; arrow/Enter selection preserved.
- [x] 2.2 Merge Locations + Connections through `composeLocationStrip` (moved out of the panel controller into the overlay seam), grouped System / Local / Network / Connections, with type-ahead filter and per-row Open / Connect / Connected actions; availability stays honest (Unknown never offline).
- [x] 2.3 Confirm dispatches `locations.open` / `connections.connect` via the gateway and reports the executed id so the shell refreshes registry-dependent state.

## 3. Strip removal

- [x] 3.1 Delete the inline locations strip JSX, its registry failure lane, `locationRevision` / `onLocationMutation` plumbing, orchestrator `activateLocation` / `refreshLocations` / `publishLocations` / `failLocations`, controller `activatePaneLocation`, strip CSS, and orphaned location test ids.

## 4. Tests and verification

- [x] 4.1 Update unit tests, the chrome wiring audit, and pane test ids for the new shape; add coverage for grouping, filter, connect action, and anchoring target.
- [x] 4.2 Update the `live-pane-chrome` Playwright spec to drive the drive-menu button and dropdown instead of the strip.
- [x] 4.3 Run frontend vitest, typecheck, contrast/row-motion gates, regenerate the command-boundary inventory, and `openspec validate locations-drive-menu --strict`.
