## Why

The approved Appearance image replaces long option lists with a clear section navigation, visual theme choices, compact controls and a live file sample. Reproducing that image requires a complete working dialog, including its visible settings search, rather than cosmetic changes to the existing lists.

## What Changes

- Rebuild the Config UI composition to match appearance-settings.png using the shared visual foundation.
- Ship visual theme choices, independent density/icon-size controls and a bounded live sample driven by the same appearance tokens as real rows.
- Implement the visible settings search, keyboard result navigation, no-results state and focus-to-setting behavior across the existing four sections.
- Preserve all existing themes and setting values; keep the reference's three primary tiles and expose neutral Dark through a clearly labeled additional-themes disclosure.
- Retain immediate Appearance persistence and truthful write errors; apply the shared visual language to Keymap, Tools and General while preserving their existing persistence contracts.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `desktop-config-ui`: Reference-matched settings layout, visual controls, search and bounded preview.

## Impact

SettingsOverlay, AppearanceSection, KeymapSection, ToolsSection, GeneralSection, appearance controllers, shared styles, and existing config e2e tests. No new stored setting or backend search endpoint. Depends on workspace-visual-foundation and completed themed-file-icons. Visual delivery is mandatory; settings search is included, superseding the proposal's earlier optional sequencing.

Implementation order and binding acceptance: [PLAN.md](../../../../design/workspace-refresh/PLAN.md) and [VISUAL-CONTRACT.md](../../../../design/workspace-refresh/VISUAL-CONTRACT.md). All tasks are planned; no implementation or product-loop result is claimed by this proposal.

## Decision record

No ADR — non-architectural change

