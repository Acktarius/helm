# 0177. History keeps failed items and retries them as linked jobs, filtered in core

- **Status**: Accepted
- **Date**: 2026-12-06
- **Area**: Operation engine, queue journal, frontend API, desktop/TUI/CLI History
- **Related**: openspec/changes/archive/2026-12-06-history-tab-improvements/, ADR-0176 (transfer
  options, journal format 11)

## Context

Operations History kept only the newest 50 finished jobs for 14 days, could not be narrowed to "what
failed" or "what touched this folder", and could not act on a row. After a restart Helm no longer knew
which files of a job had failed, so "try the failed files again" meant rebuilding the selection by
hand. A separate action journal was considered for this and set aside in favour of improving History.

## Decision

The queue journal keeps each finished job's failed items (source, target, reason; at most 1,000 per
job) in one `FailedItems` record written before the terminal record, under journal format 12, declared
lazily, and kept through compaction. A retry is a new job of the same operation holding only those
items, planned again against the current file system with the original conflict and error policies;
copy and move use a `TransferPairs` request because failed files deep in a tree have different target
folders. The retry records `retry_of`, the original shows its newest `retried_as`, and submitting a
retry acknowledges the original's failures (it no longer needs attention); retrying again is allowed.
History filtering (status group, operation types, path text) and per-status counts are computed by the
engine on the History window query, never in a frontend; path matching uses lower-cased search text
cached on each finished job so a 100,000-job History filters within the 30 ms type-to-filter budget.
Retention is two typed settings (`history.keep_jobs`, `history.keep_days`) applied when saved, with a
dry run. Reveal is a core command (`queue.reveal`): source in the active pane, destination in the
other, nearest existing ancestor when the item is gone.

## Alternatives considered

- **A separate action journal** — rejected: a second durable log of the same operations, with its own
  retention and recovery, duplicating what the queue journal already records.
- **Inline failed items into the `Terminal` record** — rejected: makes the hot terminal record large and
  changes an existing record's shape.
- **Resume the original job instead of a linked retry** — rejected: a finished job's plan is stale; a
  new job re-decides conflicts and refusals against today's disk and keeps both outcomes in History.
- **Filter in each frontend** — rejected (P1/P2): frontends hold windows, not full listings, and
  `helm-cli` must give the same answer.
- **Chosen** — durable failed items + linked retry + core filtering, as above.

## Consequences

### Positive

- Failed files survive restart and compaction; Retry, Show source and Show destination work the same
  from desktop, TUI and `helm-cli`.
- One filter implementation, measured by `helm-cli bench --check` (`history-filter-path`,
  `history-filter-status`).

### Negative

- Older builds refuse a format-12 journal, as with every earlier format change.
- The search cache costs about 10–25 MB per 100,000 finished jobs.
- A retry starts with default transfer options (no Verify, per-job speed limit or file filter from the
  original); carrying them over is a follow-up.

### Neutral

- "Problems" still lists a retried original (it did finish with errors); only its attention is cleared.

## References

- Archive: openspec/changes/archive/2026-12-06-history-tab-improvements/
- Specs: openspec/specs/operation-engine/spec.md, openspec/specs/queue-persistence/spec.md,
  openspec/specs/frontend-api/spec.md, openspec/specs/queue-ui/spec.md, openspec/specs/helm-tui/spec.md,
  openspec/specs/settings-store/spec.md
