## Context

FilePanel consumes bounded windows, core-owned cursor/selection and pane-addressed chrome. Current specs require a header capacity strip and basename-only Name cells; both differ from the approved images. System icons and independent icon sizing belong to themed-file-icons and must not be reimplemented.

## Goals / Non-Goals

**Goals:** Reproduce both reference panes while preserving navigation, sorting, filtering, remote identity, asynchronous state and performance.

**Non-Goals:** New VFS queries, full-directory frontend state, thumbnails, per-file native I/O, new density IDs or revised core selection semantics.

## Decisions

1. **Match region geometry.** Apply the foundation manifest to tabs, breadcrumbs/filter, shared header/row grid, footer and splitter. Keep container-width adaptation for each pane. Default split is 50/50 only when no saved split overrides it.
2. **Display complete names.** Name shows the full entry name even with Ext visible, matching the approved images. Ext still uses the last non-leading dot and SortKey::Ext. Keep exact accessible names, typed paths and activation identity; update only the display requirement and its regression tests.
3. **Move capacity, not its source.** Move the existing snapshot/cache-driven capacity view into the footer with count/selection information. Preserve startup cache hydration, pending/unavailable/invalid arithmetic behavior and no new native polling. Show available/total once; active-state emphasis comes from pane focus, not inconsistent meter meaning.
4. **Maintain core state styling.** Separate classes/roles for selected, cursor, selected+cursor, hover, active and inactive. Do not clear selection when focus moves or use hover as keyboard focus. Demonstrate all state combinations in supplemental real-rendered captures.
5. **Preserve useful omitted controls.** Refresh remains available through a compact pane action or pane menu and Ctrl+R; the action targets the addressed pane/tab through the gateway. Keep location/provider identity, drag targets, context actions and stalled/failed listing recovery available.
6. **Keep work bounded.** Colors/sizing cannot re-enumerate directories or introduce layout reads into each file row. Use existing icon scheduling and clamps; no row animation.

## Risks / Trade-offs

- Moving headers breaks fixed virtual geometry → assert token height and header/row alignment at every density/icon combination.
- Full names reduce horizontal room → ellipsis only the display, preserve accessible full name and pane-responsive columns.
- Footer conversion loses unknown states → retain all capacity cases with deterministic tests.
- Reference icons are platform-specific → use the pinned canonical theme and document fallback evidence separately.
- Long remote paths and narrow splits → pane-local adaptations preserve address, filter and refresh access.

## Migration Plan

Implement after settings to avoid concurrent edits to common row presentation. No state migration. Replace affected source-layout assertions with useful behavioral/geometry coverage where appropriate; do not weaken core regressions. Revert presentation coherently if necessary; retain the completed icon-size contract.

## Open Questions

Resolved 2026-09-07 evening: live defaults were too large against the pane mockup.
Compact/default/comfortable are 22/27/33px; listing icons 14/16/20px; chrome glyphs
14px; per-pane filter is a magnifier that expands under the path strip. Unpictured
loading/error/remote states still inherit the same system and require explicit captures.
