## Why

Audit Phase 5 found that conflict questions leave keyboard focus in the file pane and consume layout height. Windows rename and trash cannot yet supply safe inverse receipts, while the shortcut still reports an internal error. Initial reading is stable after ADR-0144, but navigation must not publish new rows with old breadcrumbs.

## What Changes

- Focus a bounded, modeless conflict overlay on Skip; keep Tab within its controls, add labelled answer keys and explicit Skip all, and retain dismissal without deciding.
- Add a core-owned Overwrite older answer: replace only regular files with known, strictly older destination timestamps; preserve equal/newer files and refuse unknown comparisons. Carry it through CLI, TUI, journal and desktop.
- Close Operations on Escape from inside it, and contain long attention text.
- Expose short, truthful Windows Undo reasons and suppress unavailable keyboard activation using the shared status query. Keep strong identity requirements; do not infer safe reversal from size/time.
- Prevent window-only refreshes from pairing a new listing source with old chrome; verify initial reading/count/full sorted reveal and path coherence.
- Record native large-directory measurements, distinguishing process-cold starts from proven storage-cold reads.
- Follow-up from F8 feedback: cycle delete-confirmation actions with Left/Right while preserving native Enter, Escape and target-list scrolling.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `queue-ui`: focused modeless conflict overlay, answer shortcuts, Escape and unavailable Undo behavior.
- `conflict-policy`: conditional overwrite of older files, including job-scoped apply-to-all.
- `operation-undo`: concise unavailable reasons without weakening inverse guards.
- `file-panel`: publish matching path and rows across listing-source changes.
- `frontend-api`: additive conditional answer/availability and bounded chrome source identity.
- `desktop-config-ui`: arrow navigation between trash/permanent-delete confirmation actions.

## Impact

Shared additive conflict policy/decision and availability fields in helm-api; helm-ops collision execution and durable decisions; CLI/TUI consumers; desktop queue, keyboard routing and pane projection. Existing native Windows CDP and headless harnesses provide product verification. No new dependencies. Storage-cold measurements require verified cache conditions, not just a new process.

## Decision record

[ADR-0158](../../../../docs/adr/0158-match-pane-chrome-to-the-listing-source.md) records how the desktop matches pane chrome to the listing source while keeping same-source scrolling to one bounded query.
