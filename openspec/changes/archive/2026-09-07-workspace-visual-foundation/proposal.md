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

Implementation order and binding acceptance: [PLAN.md](../../../../design/workspace-refresh/PLAN.md) and [VISUAL-CONTRACT.md](../../../../design/workspace-refresh/VISUAL-CONTRACT.md). All tasks are planned; no implementation or product-loop result is claimed by this proposal.

## Decision record

This change is recorded as ADR-0099
(docs/adr/0099-workspace-refresh-amends-the-identity-palette-and-icon-rules.md),
accepted 2026-09-07, which amends ADR-0072 on three points: the Night Helm Mk II
palette is superseded by values measured from the approved rasters, the
"all icons monochrome Phosphor" row-icon clause is superseded by themed native
artwork with the bundled fallback (ADR-0096/0098), and the 18/22/26px density
grid is superseded by the user-approved 27/33/39px normalization. ADR-0072
carries the amendment pointer; ADR-0049's attribute-before-first-render rule and
ADR-0050's no-row-motion gate are retained unchanged.

Two measured gaps are carried forward rather than closed here, and are recorded
as `limit` in the change's evidence, never as a pass:

- **Icon box.** The approved references draw row file icons at roughly twice the
  shipped `medium` `--row-icon` (measured 29x26px in a 33px row, ~0.85 of row
  height, against 14x14px / 0.42). Closing it means re-picking an axis three
  ADRs treat as independent, and it composes with density through
  `min(var(--row-icon), var(--row-height))`. The user decided on 2026-09-07 to
  resolve the scale in `workspace-pane-redesign`, which owns row composition.
- **fn-bar type step.** Nine of ten full registry labels ellipsise at every step
  from 12px to 16px at 1280px, so the bar is held at `--text-sm` where the most
  of each title survives. The reference's 16px bar draws short labels, which
  land with `workspace-shell-redesign`.

Composition — the toolbar, pane footers, settings tiles and segmented controls,
and the short fn-bar labels — is deliberately not delivered here; 50 region
verdicts are `deferred` to `workspace-pane-redesign`,
`workspace-shell-redesign` and `workspace-settings-redesign`, each with a
measured gap and a scope citation into that change's own design doc.
