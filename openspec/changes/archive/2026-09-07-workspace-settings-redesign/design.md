## Context

The current Config UI is a native dialog with Appearance, Keymap, Tools and General. Appearance uses repeated listboxes and typed live updates. The approved settings image is the layout target, including its search field. Foundation supplies tokens and comparison infrastructure.

## Goals / Non-Goals

**Goals:** Reproduce the dialog, ship its visible controls, and preserve honest storage/focus behavior.

**Non-Goals:** New settings schema, backend search, new preference categories, changed theme defaults or replacing per-section persistence semantics with blanket autosave.

## Decisions

1. **Compose the pictured dialog.** Use the existing modal/overlay lifecycle with sidebar, grouped content and footer. Match measured bounds, spacing, backdrop, theme previews and sample rows. Adapt with bounded internal scrolling at smaller native windows; the close action and focused field must stay reachable.
2. **Preview real styling.** Render miniature theme tiles and a fixed six-row sample using shared appearance roles and row/icon geometry. Static synthetic entries are presentation data, labeled as a sample; do not query or alter real panel state to render them. Avoid mounting additional live FilePanel instances.
3. **Retain every theme.** Principal choices are Daylight (light), Night Helm (night-helm), System. A visible More themes disclosure exposes neutral Dark, including when Dark is already selected; selected state must never be concealed. This addresses the reference's omitted supported option without squeezing a fourth equal tile into the pictured row.
4. **Reuse persistence controllers.** Compact choice groups use native radio semantics or fully keyboard-operable equivalents, with selected and focused state distinct. Re-query committed settings after writes; a failure keeps the last confirmed value and shows the typed reason. Rapid changes cannot render stale success. Footer says Saving, the current error, or the immediate-apply message truthfully; Done dismisses, not commits.
5. **Search existing settings.** Define a finite presentation index with stable setting/control IDs, section, label and descriptive keywords. Do not index stored values, paths, credentials or dynamic command contents. Case-insensitive text narrows results; Enter selects a result's section and focuses that control after mount. Escape clears a nonempty query first, then uses normal dialog dismissal. Searching must not arm keymap capture or dispatch workspace shortcuts. Existing keymap command search stays inside Keymap.
6. **Unpictured sections inherit.** Group existing keymap actions, tool/editor/viewer controls and general/safety controls using foundation form rows. Keep their current validation and explicit-save/reset confirmations. Do not extrapolate new controls.

## Risks / Trade-offs

- Sample drifts from real rows → share presentation tokens/helpers, test geometry equality and size clamp.
- Search steals chords → exercise editable-target and overlay guards with workspace state assertions.
- More themes hides active Dark → automatically expose current choice and preserve keyboard reachability.
- Rapid settings updates race → test refusal and out-of-order completion against the existing controller boundary.
- Long labels/small windows → internal scroll and focus visibility; no inaccessible fixed dialog height.

## Migration Plan

Implement after foundation. No persisted data migration. Update the user guide and existing config e2e suite. Preserve stable hooks where possible and update tests deliberately where control semantics change. Rollback restores presentation while retaining valid stored preferences.

## Open Questions

None about direction or search scope. Reference geometry is consumed from the foundation manifest. If safe native semantics cannot reproduce a particular control exactly, show the specific discrepancy and solution before a visible departure.
