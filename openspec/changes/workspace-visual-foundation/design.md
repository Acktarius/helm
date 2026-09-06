## Context

The user approved the three images in design/workspace-refresh and requires visual fidelity. ADR-0072 and desktop-theming still require Mk II values; those requirements must change explicitly. The completed code from themed-file-icons adds system artwork and independent icon size, but its remaining verification/archive work must finish before this sequence changes those contracts.

## Goals / Non-Goals

**Goals:** Translate the approved reference into measurable app-owned geometry and semantic tokens; implement the common visual foundation; establish reproducible comparisons; preserve core and terminal contracts.

**Non-Goals:** New framework, new theme IDs, changed defaults, raster screenshots used as app UI, new listing state, a second icon resolver, or final settings/pane/shell composition in this change.

## Decisions

1. **Reference first.** Use VISUAL-CONTRACT.md and its hashes. Measure pixels and scale before selecting CSS values. A token-only recolor without geometry and typography evidence is insufficient. Produce a real-rendered row/control proof before the full layout; resolve any density/contrast conflict with concrete evidence rather than silently choosing between requirements.
2. **Extend semantic tokens.** Update tokens.css and existing control styles, introducing a role only when the approved states need a distinct meaning. Blue selected state and brass cursor must remain separate. Preserve explicit/system parity and initial theme application. Do not copy literal component colors or replace the existing theme engine.
3. **Keep icon architecture.** Consume the completed themed-file-icons contract, revise the older all-monochrome requirement, and retain licensed Phosphor chrome/fallback artwork. Pin the host theme in canonical evidence. Missing themed icons remain normal fallback, not a row-blocking failure.
4. **Real-webview evidence.** Extend existing e2e helpers and screenshot support; keep semantic tests and visual comparison separate. Save geometry, environment and region comparisons. Reuse installed tooling; do not add a new renderer/harness or broad dependency without resolving repository requirements.
5. **TUI remains a terminal.** Update Night truecolor RGB roles from the same finalized desktop token values and check their equivalence. Preserve named-color fallback and system colors. This replaces the old copied Mk II values without a desktop-shaped TUI redesign.
6. **Identity record.** Implementation records an ADR amending ADR-0072's palette and icon rule, applying the user-approved 27/33/39px density correction and preserving motion. Historical candidate artifacts remain intact.

## Risks / Trade-offs

- Generated row pitches differ → user approved a uniform 1:1 reference/CSS scale and shared 27/33/39px grid. Normalize both panes and the live sample; retain a record of source differences.
- Native glyphs/fonts differ → pin canonical environment, disclose platform differences, never mask whole icon or text regions.
- Shared CSS impacts other dialogs → inspect representative viewer, find, conflicts and connection overlays without redesigning them.
- Flat pixel scores hide defects → require individual region verdicts and semantic/geometry assertions.
- Reference color below contrast → show the measured conflict and a concrete correction; no hidden palette drift.

## Migration Plan

Implement after themed-file-icons closes. Keep stored theme and density IDs and API schema unchanged. Update truecolor mapping/tests and docs in the same change. Rollback is a coherent code/token revert; it must not rewrite user settings. Archive after scoped tests and foundation evidence pass; dependent layouts have their own gates.

## Open Questions

Measurement must establish the reference scale, native client crop, supported capture scaling and canonical icon/font environment. These are named task outputs, not permission to improvise a new look. Any new harness need requires the AGENTS.md infrastructure decision; a missing cross-platform runtime remains unverified rather than falsely passed.

## Resolved measurement decisions — September 6, 2026

The user approved 27/33/39px compact/default/comfortable rows and normalization
of both panes and the live sample. They also approved the smallest darker-brass
text correction needed for 4.5:1 and cursor-outline correction needed for 3:1.
See VISUAL-CONTRACT.md for their exact words and the retained requirements.
Stored IDs and the independent 12/14/20px icon choices are unchanged.
