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

## Trace corrections (recorded during implement, unit 1.1)

A read-only code trace (`.forge/sessions/20260910T065327Z-pane-operation-reconciliation-7a9501/tasks/1.1/trace.md`)
found five places where the decisions above assumed something the existing code does not
provide. The decisions stand; these are the corrected means of reaching them.

1. **Identity evidence must be built, not consumed.** `crates/helm-core/src/provider_identity.rs`
   computes a *display* identity (Local/SFTP/Network label, free space) and carries no
   per-object continuity information. Decision 5's "resolve fresh verified identities" therefore
   needs a new, small identity-evidence concept owned by core, with the local provider supplying
   real evidence and every other provider returning none. Fail closed exactly as decision 5
   already requires: no evidence means the source stays unmarked and its retryable outcome stays
   visible. The open question about which providers qualify is answered by implementation, not
   assumed away.

2. **The captured intent carries the source→outcome mapping.** `FileOutcomeRow::Settled.path`
   is the item's *destination* (`helm-ops/src/engine.rs:463-529`, every `push_file_outcome_row`
   call site passes `item.target()`), never the source path and never an `EntryId`. Reconciliation
   cannot ask an outcome row which marked source it belongs to once the names diverge
   (rename-on-copy, collision rename). The captured operation intent must therefore record the
   source→destination pairing itself at submission time.

3. **`FileOutcomeResult` has no `Cancelled`, and rows expire.** Variants are `Succeeded`,
   `Skipped`, `Failed`; a cancelled job's unreached items simply have no row, and retained rows
   are evicted to `FileOutcomeRow::Expired` under the engine's caps. Reconciliation treats "no
   row" and "expired row" as *not proven successful* — the mark stays. Only an explicit
   `Succeeded` row clears a mark.

4. **Pending-cut state moves into core.** The accepted-offer / single-consumption tracker
   (`CutTracker`) lives in `helm-platform` + `apps/helm-desktop` and is invisible to `helm-core`,
   `helm-cli` and `helm-tui`. `AGENTS.md` P2 ("if it can't be driven via `helm-cli`, it isn't
   finished") decides this: core owns a bounded pending-cut set derived from the owned offer, and
   the desktop remains the OS-clipboard ownership authority that reports into it. The
   file-interchange requirement is not scoped down to desktop-only.

5. **A context revision is new.** `Tab::selection_revision` bumps only on selection mutations;
   `ListingSession::generation()` bumps on sort/filter/landed batches but not on plain cursor
   movement. Decision 4's "the user has not since moved the cursor, changed sort/filter or
   navigated" needs its own signal; it is not a counter that already exists.

6. **This change defines the captured-request type.** `copy-move-dialog`'s specs never name a
   captured accepted request, so there is no type to consume. The seam is real —
   `import_files_request` / `to_job_request`, both immediately before `engine.submit(...)` — and
   this change defines the shared capture there. `copy-move-dialog` consumes it rather than
   inventing a second one.

## Identity implementation

Listing workers carry optional bounded object identity in VFS metadata and core's
internal listing table. The identity is not exported in frontend rows, and pane
commands do not perform extra provider reads. Local Unix metadata uses device,
inode and creation timestamp together; if that timestamp is unavailable, identity
is unavailable. FakeVfs gives each node an identity that survives rename and
changes on replacement. Other providers currently supply no evidence.

Rename follows a destination only when its observed object identity matches the
captured source. Listing slot stamps separately prevent recycled row IDs from
being mistaken for surviving rows. Neither rule restores old IDs across a generic
rescan: epoch changes still invalidate the operation's continuity and previous
selection snapshot. Thus local identity support proves in-epoch rename continuity,
not automatic restoration after every refresh.

## Clipboard ownership across asynchronous work

Cut exports carry an optional bounded core-offer token through the native write.
Ownership loss and failed-write cleanup name that token, so results from an old
request cannot clear a newer staged offer. Native ownership tracking is separate
from the consumed-paste record: a successful new write replaces old tracking,
while repeated Paste of one accepted Cut still refers to its existing job.
Ownership observation runs even on platforms where atomic clipboard clearing is
unavailable; lack of atomic clearing never authorizes a best-effort destructive
clear.

The optional `FileExport.cut_offer` field and optional cleanup-command argument
are additive wire changes. Schema snapshots and all shipped consumers change
together; existing callers can omit the field. There is no persistent clipboard
history or stored-data migration.

## Refreshing visible completion state

Workspace queries reconcile terminal outcomes before publishing restore
availability. Desktop's queue callback requests a refresh only after an
authoritative terminal job response; active and parked jobs do not trigger it.
Clipboard actions refresh after completion or cleanup. These callers and the
ownership observer share one coalesced refresh: read Workspace first, then
invalidate the two currently visible row windows. This reuses bounded row reads
and never changes the active pane or tab.

Each context-menu instance retains its captured intent through closing and
command dispatch. Restore availability still comes from current Workspace state,
and activation still checks the originating context. Closing the menu must not
invalidate an accessor that interrupts the shared command route.

## Source compatibility and release scope

Adding `Metadata.object_identity` and `FileExport.cut_offer` requires Rust
callers that construct those structs to supply the new fields. Every affected
workspace provider, fixture and consumer changes together; unsupported providers
use `None`. Optional serialized fields preserve older JSON input. This is a
workspace change, not a crate publication, so package versions are not bumped
here. A separately published Rust API release must treat the constructor change
as source-breaking and version it accordingly.

## Final-review source capture and Cut proof

Capture each marked source's row and slot stamp under the same listing lock as
its submitted name. Completion must compare that original capture before clearing
a mark or admitting a source to Restore. Capturing a fresh stamp only at completion
would accidentally authorize a same-epoch replacement that arrived in between.
Valid siblings remain eligible when another captured source was replaced.

Per-row outcome proof includes captured Cut sources independently of marked
sources and the cursor. A user may clear marks and move the cursor after staging
Cut; successful moves still lose pending-cut state before delayed watch removal,
while skipped sources retain it. Existing bounds, offer ownership and single-job
consumption remain unchanged.
