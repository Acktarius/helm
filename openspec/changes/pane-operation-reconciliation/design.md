## Context

Audit findings five and seven show an absent cursor after removal/rename and copy marks that invite a repeated operation. The operation engine already records file outcomes, and clipboard Cut already has an accepted-offer single-consumption contract. Listing IDs are valid only within their entry epoch; a generic rescan intentionally clears old selection.

## Goals / Non-Goals

**Goals:** completed items, retryable items, the current row and clipboard state remain understandable after asynchronous work.

**Non-Goals:** rebuilding the queue, adding another confirmation dialog, changing generic rescan identity rules, or treating Restore selection as file Undo.

## Decisions

1. Capture operation intent in core at accepted submission: originating tab/listing identity, selected sources, cursor/order position, selection revision and user-navigation revision. Store potentially large source membership beside the existing job in core, not in the frontend. Reconcile only recorded successful outcomes; accepted, running, skipped or failed is not success. Publish bounded invalidations and summaries. `copy-move-dialog` owns earlier preflight and its captured request; this batch consumes that exact accepted scope.
2. Copy clears completed source marks at terminal reconciliation only if the relevant selection revision and originating view still match. Partial jobs leave failed/skipped/unprocessed sources marked where their identities remain valid. User changes while the job runs always win. Serialize overlapping job reconciliation with revision checks so one job cannot erase another/newer selection. A second deliberate copy remains allowed; no time-based duplicate suppression.
3. Keep one previous completed-copy selection in core per tab, with source/session validity information. An explicit Restore previous selection command and pane action replace current marks with the surviving verified prior sources; disable/refuse when none can be safely resolved. Ordinary refresh/navigation invalidates the snapshot. This is a selection convenience, not a new durable history or Undo slot.
4. For Move/Delete, retain an unaffected current item. If it disappears, choose the survivor now at its former ordered position, otherwise the preceding survivor; fall back to a flagged parent row if that is the only row, or no cursor in a truly empty listing while retaining pane focus. Rename follows the confirmed destination identity into its new sort position. Apply only if the user has not subsequently moved cursor, changed sort/filter, navigated or switched the originating tab's context. Do not steal active-pane focus.
5. Never reuse an old-epoch EntryId. Normal epoch adoption first clears old marks as required today. Operation-specific reconciliation can subsequently resolve its captured sources against fresh provider identity/evidence and create new marks/cursor; a basename alone is insufficient proof that a replacement is the same object. If a provider cannot establish continuity, leave the uncertain item unmarked and expose the retryable job outcome; do not select a replacement by guessing. Test this explicitly with rescan and same-name replacements.
6. Copy/Cut staging preserves marks. Pending Cut is a separate visual state based on the owned clipboard offer, not a selection flag. Successful moved sources lose that indication; outstanding sources remain visibly pending/failed until the offer is replaced or explicitly cleared. Re-pasting an accepted Cut refers to its existing job, including partial/cancelled outcomes. Never clear a newer native clipboard owner; where atomic ownership preservation is unavailable, keep the existing conservative behavior.

## Risks / Trade-offs

- Watch events racing job completion → test both orders and source replacement; preserve epoch guards.
- Confusing clipboard pending state with selected state → separate appearance and accessible description, with outcome feedback.
- Providers without persistent object identity → fail closed on uncertain restoration; report limits, not false success.
- Two simultaneous jobs → compare captured revisions before each terminal reconciliation and retain newer input.

## Migration Plan

Implement after `pane-selection-contract`. Consume existing per-file outcomes from the operation layer/`workspace-operations-redesign`; extend bounded core observations only if needed. Inline rename builds on this cursor contract. Update all affected API consumers and snapshots atomically; rollback code as a unit, with no stored-data migration.

## Open Questions

No product decision blocks the proposal. Native verification must name which providers support identity-preserving reconciliation; unverified providers remain explicitly limited in the resulting report.
