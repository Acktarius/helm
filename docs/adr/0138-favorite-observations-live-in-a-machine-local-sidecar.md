# 0138. Favorite observations live in a machine-local sidecar

- **Status**: Accepted
- **Date**: 2026-11-15
- **Area**: core persistence / favorites / privacy
- **Related**: ADR-0078, ADR-0119, ADR-0126, ADR-0130, [F7 archive](../../openspec/changes/archive/2026-11-15-favorite-durable-identity/proposal.md)

## Context

Favorites are reviewable user data with serialized revisions and metadata Undo.
Identity is specific to a machine and volume, while health changes after real
opens. Putting those observations into favorites would churn its revision,
conflict with manager drafts and carry machine activity into shared copies.

## Decision

Keep identity and recorded health in a core-owned, version 1 `<store-stem>-state.toml`
beside the resolved favorites store. Key bounded entries by stable favorite ID
and bind identity to the canonical target digest. Do not change the favorites
schema or revision for observations. Exclude this state from favorites sync,
import and export. This amends ADR-0078's persistence boundary while retaining
ADR-0119's metadata transactions and ADR-0126's lowest-required-schema rule.

Use the sidecar's own OS lock, bounded wait and atomic sibling replacement.
Bound input to 4 MiB and 10,000 records; prune only against a valid favorites snapshot.
Merge health monotonically with paired event/cause ordering, and order captures
independently. Keep malformed-state recovery and newer-version read-only handling
nonfatal to navigation and metadata writes. Run capture and persistence off the
Workspace lock through a bounded recorder. Publish a loaded cache for queries;
picker/search/paging/pick-only add no identity/provider/sidecar work.

Record health from actual favorite-source listing outcomes, not probes or an
activity history. `favorites.record_health=false` immediately suppresses recording
and clears health through an epoch fence, retaining identity. Re-enabling starts
empty; late or cross-process events cannot restore the prior epoch.

## Alternatives considered

- **Observation fields in favorites**: rejected because opening a folder would
  invalidate metadata revisions and carry local state into sharing.
- **One global sidecar keyed by store-path hash**: rejected because store overrides
  and tests would gain implicit coupling and orphaned state.
- **Per-visit history**: rejected because the requirement is a bounded last outcome,
  not an activity log. Identity capture ordering remains separate from health days.

## Consequences

### Positive

Metadata edits and Undo remain independent of observation writes. CLI, desktop
and TUI share one producer, validation policy and cached projection.

### Negative

Another local file needs privacy and recovery rules. A blocked capture can delay
sidecar writers, whose bounded waits may drop updates with a diagnostic. Health
reports durably recorded/coalesced outcomes, not exact cross-process chronology.

### Neutral

The path remains authoritative, and ordinary navigation works without identity.
Per-platform resolution policy is recorded in [ADR-0139](0139-favorite-identity-is-an-explicit-confined-relocation-hint.md).

## References

- Archive: [F7 archive](../../openspec/changes/archive/2026-11-15-favorite-durable-identity/proposal.md)
- Main capabilities: [hotlist-store](../../openspec/specs/hotlist-store/spec.md) and [settings-store](../../openspec/specs/settings-store/spec.md).
- Format and privacy: [favorite state](../favorite-state.md).
- Executed coverage and limitations: [coverage and limits](../../design/workspace-refresh/evidence/favorite-durable-identity/coverage.md).
