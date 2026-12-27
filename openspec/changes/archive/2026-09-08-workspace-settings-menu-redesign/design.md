## Context

The toolbar currently projects `ui.settings_open`, `ui.help_open` and
`ui.theme_cycle` from the live registry. Appearance already loads and persists
settings through typed core commands. The approved shell/settings identity and
[Settings/help design](../../../../design/workspace-refresh/SETTINGS-HELP.md) govern
materials and behavior. S01–S07 are proposed compositions, not runtime captures.

## Goals / Non-Goals

**Goals:** explicit themes, readable action grouping, complete keyboard access,
truthful read/write/retry states, shared settings state and unchanged pane work.

**Non-Goals:** redesigning the four settings sections, removing theme-cycle from
the registry, changing theme defaults/IDs, new dependencies or config schemas.

## Decisions

1. Use a labelled nonmodal popover with action buttons and a theme radiogroup.
   A native menu role would misrepresent mixed form controls. Tab traverses
   groups; arrows move pending highlight without writing; Enter/Space commits.
   Keep the trigger reachable at narrow widths and close on focus departure.
2. Query the actual stored theme on each open. Reuse the existing theme selection
   command/controller path, with explicit loading/current/highlight/pending/error
   state. Do not add a separate localStorage preference or optimistic theme writer.
   Applying only the acknowledged value makes failure semantics unambiguous.
3. Serialize theme writes; retain the saved radio selection during saving and
   mark the attempted value Pending. Keep navigation enabled. A failed write
   leaves the old theme active and exposes Retry for that exact value. Shell-level
   error ownership survives popover dismissal; detached UI must not own a write.
4. Route Open Settings and Help through the same gateway/overlay path as the
   palette. More appearance settings uses that route with Appearance entry
   context. Preserve command-derived titles and every supplied binding; omit
   absent commands and never show a raw ID as fallback product copy.
5. Keep global theme-cycle callable. The menu roster spec is intentionally
   superseded after shell archive; it is not deleted from the command catalogue.

## Risks / Trade-offs

- Shared Appearance/menu state can drift → re-read on open and reconcile existing
  settings notifications; test changes from Appearance and CLI before reopening.
- A write can finish after close → retain request/error ownership in the shell,
  ignore stale view reads, and test close/reopen while a write is pending.
- Radio focus could write unexpectedly → explicit activation rather than arrow
  commits, accessible checked/highlight distinction, regressions for no write.
- Generated geometry is approximate → measure real viewport bounds, contrast,
  focus and all S01–S07 states in the existing webview harness.

## Migration Plan

Require the completed/synced shell change first; read its active or archived slug
and preserve its latest roster/routing changes. No stored-data migration is needed.
Implement menu and shared theme state with their tests, then real entry-point
verification. Revert the UI change to roll back; saved theme values stay compatible.
Archive only after implementation tasks and product/visual checks pass.

## Open Questions

Visual approval of the proposed images remains pending. Exact native geometry and
contrast are implementation measurements, not guessed raster-to-CSS equivalence.
No unresolved product choice blocks preparation of the tasks.
