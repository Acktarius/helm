## Why

The user approved the Daylight, Night, and Appearance concept images and explicitly requires the shipped interface to match them visually. The existing Mk II palette and text-only control styling do not express that approved design, and a theme-only update has no reliable visual completion gate.

## What Changes

- Promote the three committed images to binding visual references, with a measured reference manifest and narrowly enumerated corrections; no replacement mood board or new design contest.
- Implement shared Daylight and refreshed Night role tokens, control typography, geometry and states; retain theme IDs, user defaults, immediate application, density and independent icon size.
- Establish deterministic real-webview screenshots, region comparisons and retained visual evidence before the dependent changes ship.
- Amend the Mk II palette/icon contract while preserving Phosphor chrome icons and the themed-file-icons provider/fallback path. Update the TUI's corresponding truecolor roles without importing desktop layout.
- Resolve image pixel scale versus the existing row-height contract before setting measured geometry; never silently alter density or accept a loosely similar result.

## Capabilities

### New Capabilities

- `desktop-visual-fidelity`: Binding reference assets, measurement, comparison, exception rules and visual sign-off.

### Modified Capabilities

- `desktop-theming`: Approved companion palettes and icon/density contract reconciliation.
- `visual-identity`: Record the approved workspace refresh as the current redesign input while retaining the historical V2-d exploration.
- `helm-tui`: Derive the truecolor Night roles from the refreshed identity while preserving terminal fallbacks and layout.

## Impact

Tokens and contrast checks, shared frontend controls, existing real Tauri/WebKitGTK e2e harness, design/workspace-refresh, TUI theme mapping, identity ADR follow-up, and user/developer docs. No new runtime dependency, theme ID, API shape or backend state model. Prerequisite: reconcile and complete themed-file-icons before implementing its dependent icon/density contracts.

Implementation order and binding acceptance: [PLAN.md](../../../design/workspace-refresh/PLAN.md) and [VISUAL-CONTRACT.md](../../../design/workspace-refresh/VISUAL-CONTRACT.md). All tasks are planned; no implementation or product-loop result is claimed by this proposal.

## Decision record

This change is recorded as ADR-0099 (docs/adr/0099-workspace-refresh-amends-the-identity-palette-and-icon-rules.md).
