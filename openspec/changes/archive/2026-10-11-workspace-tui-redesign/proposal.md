## Why

The desktop workspace refresh leaves the terminal frontend visually behind: file rows lack aligned columns, important prompts compete with status text, and task screens need a consistent hierarchy. The user requested a modern TUI of comparable quality, delivered at the end of `workspace-refresh`.

## What Changes

- Append order 9, `workspace-tui-redesign`, after `workspace-favorites-navigation` (8b) completes and syncs, transitively after Find (8a) and network recovery. Earlier work and dependencies remain intact.
- Translate the refreshed workspace into terminal cells: compact pane tabs and paths, aligned filename/metadata columns, blue selection, an independent brass cursor marker, useful footers and live shortcut hints.
- Redesign name/confirmation/conflict dialogs, Jobs with Active/History and transfer details, Locations/network/connections, Favorites & folders and its manager, find, viewer/quick view, command palette, Settings and Keyboard Help as a consistent keyboard-operated family.
- Preserve useful dual-pane rendering at 80 columns, active-pane rendering below 80, safe minimum-size behavior, ANSI color fallback and operation over plain SSH without special fonts or graphics protocols.
- Consume the completed desktop chain's shared operation/network/folder-navigation contracts; add terminal presentation for shared settings, help and viewer search/navigation where absent. Keep domain behavior in core.
- Prove quality with cell/style snapshots and the existing real-terminal workflows, including domain effects and bounded query checks.

## Capabilities

### New Capabilities

None. This extends the existing terminal frontend capability.

### Modified Capabilities

- `helm-tui`: workspace hierarchy, adaptive columns, independent cursor/selection, task surfaces, settings/help, contextual prompts and individual operation presentation with terminal acceptance requirements.

## Impact

Primary code: `apps/helm-tui` layout, theme, window sizing, modes, renderers and input routing. Shared core/API/CLI consumers must be checked against the final operations/network contracts before implementation; this proposal introduces no new provider, job engine, theme ID or dependency. Any newly discovered missing shared behavior needs an explicit delta and headless proof before implementation.

Design and proposed visual examples live in `design/workspace-refresh/TUI.md` and `tui-preview.html`. Examples are synthetic design material, not screenshots or claims of implemented behavior. Planning e2e was `notApplicable` — documentation and mockups only. Implementation and product-loop acceptance subsequently completed after order 8b; this change was archived on October 11, 2026. See [the executed terminal acceptance record](../../../../design/workspace-refresh/evidence/workspace-tui-redesign/e2e-record-8.3.json) for its actual coverage and limits.

## Decision record

This change is recorded as ADR-0121 (docs/adr/0121-terminal-workspace-is-cell-composition.md).
