## Context

The audit confirmed background-click, nested-drop and resize gaps while ordinary wheel scrolling, arrows and page keys generally worked. Existing `file-panel` and `file-interchange` requirements explicitly limit drops to the pane root, so both contracts must change together.

## Goals / Non-Goals

**Goals:** predictable background actions, truthful child-directory drops and a visible current row after resizing.

**Non-Goals:** same-pane internal transfers, hover-to-open folders, recursive drag navigation, or modifying working passive hover/manual scroll behavior.

## Decisions

1. A plain background click activates that pane and clears marks through core, keeping its existing cursor if valid. An empty pane remains keyboard-focusable. A background right-click activates the pane and opens a folder-scoped menu without changing marks. Paste, New folder, New file, Refresh, Sort and current-folder Properties use the captured folder context, never the unrelated marked files. Reuse implemented commands and the single gateway; disable unavailable actions with a reason. Scope comes from a typed context, not simulated row selection.
2. Internal opposite-pane and supported external OS drops share a destination resolver. A real child directory targets that directory; a regular file or background targets the pane's current directory. A flagged synthetic parent row is not a valid drop target in this batch; show refusal there. Highlight the exact child or pane and label its destination/effect. Do not open hovered folders. Keep current selection-first internal drag sourcing, Copy by default/Ctrl, Shift Move and Ctrl precedence when both are held.
3. Capture the destination's tab/session/generation and target identity at drop. Core validates before accepting the existing queued operation; a stale or replaced directory refuses instead of falling back to the pane root. Native coordinates must map to the current displayed row, not a recycled stale node. External imports default to Copy when move intent is unavailable; native exports/cancellation retain existing semantics. Clear feedback on every terminal path.
4. Resize is a distinct reason to retain a previously visible current row with minimum movement under the existing safe-region policy. A cursor intentionally scrolled offscreen stays offscreen; resize only clamps the manual viewport as necessary. Recompute visible row capacity before the next Page command; clamp short/empty directories and keep bounded window requests. Manual wheel scrolling with an unchanged cursor must still stay where the user put it; hovering or scrolling an inactive pane does not steal keyboard focus. This avoids a blanket 'always scroll to cursor' effect that would regress working behavior.

## Risks / Trade-offs

- Source/drop events from different native drag paths → assert filesystem destinations for internal and external cases.
- Parent or symlink destinations → parent refusal is explicit; real directory/symlink eligibility follows provider resolution and permission rules, with loop/self-descendant checks left to the existing operation engine.
- Shared requirement edits → rebase deltas against landed batches before archive; preserve all unchanged scenarios.
- Menus on small screens → native empty/small/large fixtures at both audited resolutions and text scaling.

## Migration Plan

Implement after `pane-selection-contract`; coordinate with `pane-parent-entry` and pending inline drafts when both are present. Update both drop specifications and UI consumers in one change. Capture native evidence and CLI disk outcomes, then update the historical audit with separate fix verification. Roll back native hit-testing and destination contracts together; no stored-data migration.

## Open Questions

None blocking proposal readiness. Verify existing native external-drop automation coverage before implementation; do not quietly substitute synthetic DOM events for required native acceptance.
