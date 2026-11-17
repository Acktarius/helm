# 0123. Core owns confirmed transfer intents

- **Status**: Accepted; destination-route scope amended by [ADR-0124](0124-favorite-destinations-confirm-recorded-sources.md); scoped-preview reuse amended by [ADR-0141](0141-accepted-transfers-commit-compact-intent.md)
- **Date**: 2026-10-16
- **Area**: Core, frontend API and transfer presentation
- **Related**: [ADR-0109](0109-single-rename-is-one-captured-inline-edit-intent.md), [ADR-0110](0110-pointer-scopes-cross-as-validated-captures.md), [ADR-0120](0120-core-owns-bounded-folder-navigation-and-captured-intents.md), [ADR-0122](0122-parked-answers-require-durable-identity-and-retry-proof.md)

## Context

F5/F6 need an editable proposal before a job exists. Selection, mount routing,
destination identity or Directory/ExactPath meaning may change while the request
is open or a provider probe runs. The headless core must own the same authority
and semantics for every frontend.

## Decision

Retain one ephemeral transfer capture per workspace, containing the raw chosen
source scope. Admit one read-only destination probe per workspace and perform
its provider work outside workspace and queue locks. Return typed meaning or
refusal plus operation, item count and known bytes or explicit Unknown.

Confirmation carries the capture, raw destination text and displayed meaning.
Probe freshly, then recheck capture, chosen scope, input revision and mount
routing before accepting exactly one deferred job and consuming the capture.
Refusal leaves the request editable. Abandonment releases it without a queue
entry or filesystem write. Outstanding provider work retains its admission
permit until it returns, including after cancellation.

A single item's existing-directory or trailing-separator target means Directory;
other single-item paths mean ExactPath. Multiple items always target a directory,
with no implicit creation. A changed meaning first refuses and displays the new
meaning; accepting it requires a second explicit confirmation. Frontends retain
the original capture and raw input rather than silently choosing again.

Validation grants no overwrite authority. Exact requests retain operation kind,
raw paths and strict publication through expansion and recovery. Directory
containment requires positive comparable storage identity or canonical evidence;
separate provider handles alone cannot establish disjoint storage. Only implicit
destination invocations open the request; addressed drop/paste routes remain
direct. Frontends present input and results while core owns interpretation.

ADR-0141 narrows the fresh-confirmation rule above for a current scoped preview
with proven shared-folder geometry. Recorded paths, exact targets, nested
routing and unproven cross-provider storage retain fresh probes. It also records
compact durable acceptance before acknowledgement and worker-side planning.

## Alternatives considered

- **Immediate F5/F6 submission** prevents reviewing or correcting a destination.
- **Frontend-only interpretation** duplicates rules and loses the headless contract.
- **Cached validation as authority** misses changed scope, routing or meaning.
- **Parallel probes and unbounded captures** increase retained work and stale ownership.

## Consequences

### Positive

CLI, desktop and TUI share confirmation/refusal semantics. Abandonment creates
nothing, provider work is bounded, and changed meaning remains a deliberate choice.

### Negative

Confirmation incurs a fresh read-only probe. Directory transfers refuse when
providers cannot establish comparable identity, even if a user expects them to work.

### Neutral

The capture is ephemeral; only the accepted job is journaled. Existing direct
transfer routes keep their behavior and the function-key bindings stay unchanged.

## References

- [Archived design and destination boundary](../../openspec/changes/archive/2026-10-16-copy-move-dialog/design.md)
- [Transfer request contract](../../openspec/specs/transfer-request/spec.md)
- [Shared frontend API](../../openspec/specs/frontend-api/spec.md)
