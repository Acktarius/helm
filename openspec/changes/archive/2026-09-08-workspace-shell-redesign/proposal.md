## Why

The approved main-window images rely on a coherent toolbar, two-pane workspace, activity strip and readable shortcut bar. The shell must complete the composition and pass whole-window comparison so locally correct settings and panes do not ship inside the old frame.

## What Changes

- Match toolbar grouping and spacing for navigation, Locations, New folder, Quick view, Find files and Settings using the single existing command gateway.
- Restyle activity and function-key bars to the references while keeping commands, live bindings, hide preference, queue access and global Undo available.
- Show truthful single-job progress and valid pause/cancel controls; retain aggregate and multi-job behavior, errors, recovery and indeterminate states.
- Preserve native OS decorations; implement the app-owned composition instead of painting fake window controls or prototype captions.
- Complete whole-product visual acceptance in Daylight and Night, settings-in-context, all supported themes and target window sizes, plus real keyboard/pointer workflows.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `desktop-shell`: Reference-matched app-owned workspace frame and routed toolbar.
- `queue-ui`: Reference activity presentation with truthful single-/multi-job controls.
- `desktop-playwright`: Full redesign acceptance evidence and baseline governance.
- `desktop-discoverability`: Compact eight-action shortcut roster, live binding labels, and relocation of Find and the overlay menu into the toolbar without losing access.

## Impact

main.tsx and extracted shell presentation components as needed, FunctionKeyBar, existing queue views, styles, existing desktop e2e harness and docs. No new product command semantics or aggregate API. Depends on workspace-pane-redesign; full acceptance also requires workspace-settings-redesign and workspace-visual-foundation. Native titlebar replacement and new platform test infrastructure are not implied.

Implementation order and binding acceptance: [PLAN.md](../../../../design/workspace-refresh/PLAN.md) and [VISUAL-CONTRACT.md](../../../../design/workspace-refresh/VISUAL-CONTRACT.md). All tasks are planned; no implementation or product-loop result is claimed by this proposal.

## Follow-on operations work

[workspace-operations-redesign](../2026-09-09-workspace-operations-redesign/proposal.md)
follows this change's completion and spec sync. It replaces aggregate-only
multiple-job presentation with individual progress/controls, Active/History and
core-backed transfer details. Keep this change's tasks and acceptance intact;
the follow-on owns the new behavior and its API work.

## Decision record

This change is recorded as ADR-0101 (docs/adr/0101-the-toolbar-resolves-its-pane-at-activation.md)
and ADR-0102 (docs/adr/0102-chrome-never-reads-larger-than-the-listing.md).
