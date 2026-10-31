# 0126. The favorites store writes the lowest schema version its contents need

- **Status**: Accepted
- **Date**: 2026-11-01
- **Area**: core persistence / favorites
- **Related**: [favorite-places archive](../../openspec/changes/archive/2026-11-01-favorite-places/), [ADR-0119](0119-favorites-use-stable-typed-identity-and-serialized-v2-transactions.md), ADR-0127

## Context

Favorite places add pair records and per-target view presets to `hotlist.toml`.
ADR-0119's v2 schema rejects unknown fields, so a v2-only build would read a
file with places as malformed rather than as newer. Most users never create a
pair or preset, and they should keep being able to roll back to an older build.

## Decision

Keep one in-memory model and derive the document version at every publish from
its contents: v3 if any record is a pair or any target carries a non-empty
`view`, otherwise v2. Never store the version on the snapshot. Read v1 (legacy
migration), v2 and v3; reject versions above 3 and v2 documents that contain
place fields with typed errors, never an empty replacement collection.

Before the first v3 publish over a v2 file, inside the transaction lock, create
`hotlist.toml.v2.bak` with create-new semantics. An existing backup is left
byte-untouched and the publish proceeds; only a failure to create it aborts the
publish and leaves v2 intact. A transaction that removes the last pair and preset
publishes v2 again. Store-mutation Undo uses the same rule. The v1 migration
backup keeps its identical-or-fail rule.

## Alternatives considered

- **Optional place fields inside v2** — rejected: older v2 readers report a
  malformed file, and "v2" would stop naming one schema.
- **Always write v3 from a places-capable build** — rejected: blocks rollback for
  users who never use places.
- **Identical-or-fail v2 backup (the v1 rule)** — rejected during implementation:
  after any downgrade the v2 file differs from the first backup, so every
  re-upgrade would fail until the user moved the backup aside.

## Consequences

### Positive

Users without places stay on v2 and can roll back freely. A v3 file is refused
by v2 builds as an unsupported version, not misread. Rollback is documented:
remove pairs and presets so the next write is v2, or restore the backup and lose
later edits.

### Negative

The backup reflects the first upgrade only; later v2 states are not backed up
again. A future schema change must extend the content-derived version rule
rather than bumping a constant.

### Neutral

No session-store change; presets and Undo-open receipts are never persisted.

## References

- [Hotlist store contract](../../openspec/specs/hotlist-store/spec.md)
- [Store documentation](../favorites-store.md)
- [Evidence](../../design/workspace-refresh/evidence/favorite-places/README.md)
