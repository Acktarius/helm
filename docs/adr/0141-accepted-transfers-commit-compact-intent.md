# 0141. Accepted transfers commit a compact intent before acknowledgement

- **Status**: Accepted
- **Date**: 2026-11-17
- **Area**: Core transfer confirmation, operation admission and queue persistence
- **Related**: [ADR-0123](0123-core-owns-confirmed-transfer-intents.md) (scoped-preview reuse amended), [ADR-0124](0124-favorite-destinations-confirm-recorded-sources.md), [ADR-0140](0140-a-rescan-reconciles-the-listing-in-place.md)

## Context

The desktop audit measured about 1.5 seconds before Copy became usable and
another 2 seconds after Enter for 135,311 files. Confirmation repeated the
destination probe, expanded every source path and encoded the request while
holding shared locks. Moving acknowledgement ahead of the journal would hide
that delay but could silently lose an accepted job after a crash.

A listing generation also changes when a view refreshes or sorts. It cannot
stand in for the identity of an already captured choice.

## Decision

Freeze a scoped directory choice as immutable shared native leaves and listed
facts beside one source parent, with chosen slot identities and stamps. Keep
pane, tab, source, epoch, selection, cursor and mount fences. A generation-only
change remains valid only while the captured chosen identities survive.

Amend ADR-0123's fresh-confirmation rule narrowly: a current successful preview
may supply the observation for a scoped directory transfer with positively
proven shared-folder geometry. Recheck capture, destination, alias and routing
before consuming it once. Recorded sources, exact targets, nested routing and
unproven cross-provider geometry retain fresh checks. A preview grants no
overwrite authority; live planning and execution still enforce storage safety.

Prepare admission encoding on the off-lock preview worker and retain it with
bounded reconciliation. Reuse it only with the current proven preview; callers
without one still prepare on an off-lock confirmation worker. Prepared admission
belongs to one engine and is consumable once.
Durably append and sync the exact intent before returning its job id. Expand
full paths, scan sources and commit the execution plan in the Preparing worker
before any item mutates storage.

Persist shared-parent intents in journal format 7 with exact native-name
overlays. Declare the version lazily in the same durable acceptance write.
Keep formats 1 through 6 readable and ordinary Copy/Move record shapes intact.
Older engines must refuse the version boundary instead of treating an unknown
intent as a torn final record. Compaction preserves live intent and retired
source counts. There is no downgrade writer.

Keep cache-only capture acknowledgement separate from off-lock validation.
Desktop command ordering must not retain navigation behind provider I/O. Opening
only a request must not trigger the desktop's generic workspace/pane refresh;
accepted jobs keep their normal event-driven refresh.

## Alternatives considered

- **Acknowledge before recording intent** loses accepted work after a crash.
- **Plan and encode under shared locks** makes large selections block the
  workspace and delays acknowledgement.
- **Encode only at confirmation** made opening faster but missed the close
  budget in native runs. Retain preview encoding after removing the competing
  workspace refresh.
- **Reuse every preview** lets recorded replacements or uncertain geometry
  inherit observations that their scope cannot fence.
- **Combine capture and provider validation under the frontend capture queue**
  blocks navigation behind a slow provider call.

## Consequences

### Positive

The dialog can become usable and close promptly while accepted work remains
recoverable before planning finishes. Core, CLI, desktop and TUI retain the
same intent, conflict and publication rules. Shared names avoid repeated native
string/path allocation without substituting lossy presentation text.

### Negative

Encoding still scales with selected name bytes, and durable sync still depends
on storage latency. Queues that accept compact intents require the updated
engine. Conservative paths retain fresh probes and can be slower.

### Neutral

The public frontend API, confirmation keys and job execution semantics stay
unchanged. Native timing evidence covers the Windows audit host; throughput
and audit phases 3-6 remain separate work.

## References

- [Archived change, design and verification](../../openspec/changes/archive/2026-11-17-instant-transfer-handoff/proposal.md)
- [Native and headless evidence](../../openspec/changes/archive/2026-11-17-instant-transfer-handoff/e2e.json)
- [Workspace session](../../openspec/specs/workspace-session/spec.md)
- [Queue persistence](../../openspec/specs/queue-persistence/spec.md)
- [Transfer requests](../../openspec/specs/transfer-request/spec.md)
- [Native provider names](../../openspec/specs/vfs-provider/spec.md)
