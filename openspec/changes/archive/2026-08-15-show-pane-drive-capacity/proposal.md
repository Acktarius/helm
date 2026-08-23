## Why

Each pane identifies its current drive and path, but it does not show how much storage that location has left. Adding a compact capacity strip makes this important drive context glanceable without crowding long breadcrumbs or requiring the location picker.

## What Changes

- Extend each pane-chrome snapshot with optional, atomic total/available byte values for the mounted location that serves the current path.
- Resolve that capacity in core from the same cached, longest-prefix location match used for provider identity; do not probe or poll while rendering pane chrome.
- Add a fixed-height desktop capacity strip directly below each pane's breadcrumb row and above its quick filter.
- Show a slim used-space meter plus used/free text at ordinary widths, reduce the copy to free space at narrow pane widths, and preserve alignment with an explicit unavailable state.
- Keep raw bytes in the shared contract and own byte formatting, clamping, responsive copy, visual emphasis, and accessibility in the desktop frontend.
- Prove the shared path through the headless CLI and the rendered result in the real Tauri/WebKit UI.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `frontend-api`: Pane chrome reports the optional atomic capacity of the mounted location serving the pane path.
- `file-panel`: Desktop panes present capacity below the breadcrumb row with responsive, aligned, accessible known and unavailable states.

## Impact

This is an additive shared API change affecting `helm-core`, `helm-api`, generated desktop API types, shared-shape fixtures, the CLI product proof, and desktop pane chrome. It adds no dependency, command, drive probe, timer, or background refresh. The design follows the existing location-capacity and pane-chrome ownership boundaries.

## Decision record

This change is recorded as ADR-0076 (docs/adr/0076-pane-capacity-is-a-cached-location-projection.md).
