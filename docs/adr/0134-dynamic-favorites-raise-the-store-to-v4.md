# 0134. Dynamic favorites raise the store to v4

- **Status**: Accepted
- **Date**: 2026-11-07
- **Area**: core persistence / favorites
- **Related**: [favorite-dynamic-targets archive](../../openspec/changes/archive/2026-11-07-favorite-dynamic-targets/), [ADR-0126](0126-favorites-store-writes-the-lowest-schema-version-its-contents-need.md), [ADR-0132](0132-dynamic-favorites-are-explicit-templates.md)

## Context

ADR-0126 derives the `hotlist.toml` version from contents: v3 when any record is a pair or any target carries a view, otherwise v2. A dynamic target is a new variant. Writing it into v3 would make older v3 readers treat the file as malformed. Writing v4 from every favorites-capable build would block rollback for users who never use a template.

## Decision

Extend the content-derived version. Any `template` or `remote_template`, including either side of a pair, publishes v4. With no dynamic target, pairs or presets still publish v3, and everything else publishes v2. The version is not stored on the snapshot.

Read v1 through v4. Reject a higher version, and reject a document whose declared version cannot hold the variants it contains, with the typed unsupported-version or validation error. Do not replace the collection with an empty one.

Before the first raise from v2 or v3 to v4, under the transaction lock, preserve that prior document as `hotlist.toml.vN.bak` with create-new semantics. An existing regular backup stays untouched and the publish proceeds. Failure to create the backup aborts the publish and leaves the prior file intact. Do not overwrite `.v1.bak` or `.v2.bak`. Removing the last dynamic target publishes the lower version again.

Store v4 is independent of the additive frontend API contract. New target and error variants update the snapshot-guarded contract. They do not add a protocol version.

## Alternatives considered

- **Optional template fields inside v3** — rejected: a v3 reader would report a malformed file, and "v3" would stop naming one schema.
- **Always write v4 from a build that understands templates** — rejected: blocks rollback for stores that contain no dynamic target.
- **A new top-level API version for the resolve query** — rejected: the frontend API already grows by additive, snapshot-guarded variants.

## Consequences

### Positive

Users without a dynamic favorite stay on v2 or v3 and can roll back. An older build refuses a v4 file as an unsupported version instead of misreading a template as a path.

### Negative

The backup is the first raise only. A later schema must extend this content rule rather than bump a constant.

### Neutral

Rollback is the same as ADR-0126: remove the dynamic targets so the next write drops the version, or restore the backup and lose later edits.

## References

- [Hotlist store contract](../../openspec/specs/hotlist-store/spec.md)
- [Store documentation](../favorites-store.md)
