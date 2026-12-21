# 0011. `EntryId` stability is scoped to one enumeration; holders reconcile by epoch

- **Status**: Accepted
- **Date**: 2026-07-26
- **Area**: helm-core / listing engine, workspace
- **Related**: openspec/changes/archive/2026-07-26-phase-2a-core-ui-state/, ADR-0007
- **Amended by**: [ADR-0140](0140-a-rescan-reconciles-the-listing-in-place.md) — a watch `Rescan` no longer reassigns ids; the epoch guards below remain as dormant defence

## Context

ADR-0007 introduced stable `EntryId`s so selection and the cursor survive sorting and filtering.
Their stability has one documented exception: a watch **`Rescan`** re-enumerates the directory and
**reassigns every id**. In a file manager the selection is what a later copy or delete acts on, so
a stale id surviving a rescan does not merely display wrongly — it aliases whatever now occupies
that numeric slot and targets the wrong file.

This bit **twice, on different paths**, within one change: once where a tab's selection survived a
rescan, and again where a background directory-size job wrote its result onto an unrelated row.
The second was worse than it looked, because moving that value into queryable state — correct, and
required by ADR-0004 — turned an ignorable bogus event into silent corruption of the wire
contract. The second occurrence was found by independent review, not by the fix for the first.

## Decision

Treat `EntryId` stability as **scoped to a single enumeration of a single directory**, and make
every long-lived holder reconcile explicitly:

- The session carries an **`enumeration_epoch`**, bumped only by `rescan`, never by an ordinary
  batch, sort, or filter change.
- Holders capture the epoch when they take an id and **re-check it under the same lock acquisition
  as the write or read** that uses it. A mismatch means discard, never "apply anyway".
- Selection and cursor clear on navigation and on rescan, since both start a fresh id space.

Any future component holding an `EntryId` across a suspension point — a background job, a queued
operation, a frontend round trip — **must** reconcile the same way. This is the rule the two
incidents generalise into.

## Alternatives considered

- **Globally unique ids that are never reused** — rejected: unbounded growth in a long-lived
  process, and it does not solve the real question, which is whether a held id still refers to the
  *same file*.
- **Reconcile by name instead of id** — rejected: names are not unique across a rescan either
  (a file can be replaced by a different file of the same name), and it would discard the
  cache-friendly integer identity ADR-0007 exists for.
- **Chosen — epoch-scoped ids with explicit reconciliation at the choke point.**

## Consequences

### Positive
- Reconciliation happens at one place per holder (`active_tab_mut` for commands), so the rule is
  enforced by structure rather than by remembering it at each call site.
- The hazard is now stated as an invariant future code must respect, rather than as two fixed bugs.

### Negative
- Every new `EntryId` holder must opt into the epoch check; the type system does not enforce it.
  A holder that forgets will look correct until a rescan happens under it — the exact profile of
  both incidents.
- Size-job cancellation on rescan is **lazy**, firing when the next command touches that tab,
  because the watch worker holds no reference back to the workspace. A job completing in that gap
  is not caught. Documented in `workspace/selection.rs`; closing it fully needs a reconciler
  callback from the watch worker.

### Neutral
- Watch is now wired into the workspace's session-opening path. Before that, `Rescan` could not
  occur against a live tab at all, which made the first fix **dead code that read as protection** —
  worse than no protection, and worth naming as a failure mode in its own right.

## Amendment (2026-12-21): an id keeps to one file name within an epoch

A watch patch used to hand a removed entry's slot to the next new entry, whatever its name. No
epoch moved, so a mark on the removed file reappeared on the new one, and a batch of more than 64
events could swap ids between files that both still existed. The epoch check cannot see either.

A removed entry's slot is now reused only for the same name. To keep a busy folder bounded, the
session frees all such slots once more than 65,536 are held and an entry needs a new one, and moves
the epoch under the same lock; holders then reconcile exactly as described above.

## References

- Archive: `openspec/changes/archive/2026-07-26-phase-2a-core-ui-state/`
- Specs: `openspec/specs/selection-model/`, `openspec/specs/workspace-session/`,
  `openspec/specs/listing-engine/`
