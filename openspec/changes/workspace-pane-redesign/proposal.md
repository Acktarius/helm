## Why

The approved workspace images put recognizable files and clear interaction states at the center of Helm. The existing pane chrome, capacity placement and file-list styling must be rebuilt together to reproduce that result without weakening the bounded listing or independent cursor/selection contracts.

## What Changes

- Match the reference tabs, path/filter grouping, column alignment, listing surfaces and per-pane footer.
- Show full filenames in Name while retaining the separate Ext column, matching the approved images; extension sorting and authoritative paths remain unchanged.
- Render vivid system-themed file icons through the existing bounded resolver; retain accessible filenames and quiet metadata, and distinct blue selection versus brass cursor.
- Consolidate capacity into one footer readout and preserve local/remote provider identity, loading, stall, failure and retry states.
- Keep 18/22/26px density and independent icon-size behavior unless a measured reference conflict is explicitly resolved with the user before implementation.
- Extend real-webview evidence for inactive panes, combined cursor/selection, long names, asymmetric splits, theme variants and narrow windows.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `file-panel`: Reference-matched file-pane presentation and truthful footer.
- `desktop-discoverability`: Reference path/filter organization and pane-local responsive behavior.

## Impact

FilePanel, pane styles, tabs/breadcrumb/filter/capacity views, file icon rendering, and existing pane/drag/keyboard e2e suites. Core navigation, selection, listing and sort semantics remain unchanged. Depends on workspace-settings-redesign and its visual foundation; consumes completed themed-file-icons without duplicating it.

Implementation order and binding acceptance: [PLAN.md](../../../design/workspace-refresh/PLAN.md) and [VISUAL-CONTRACT.md](../../../design/workspace-refresh/VISUAL-CONTRACT.md). All tasks are planned; no implementation or product-loop result is claimed by this proposal.
