# 0119. Favorites use stable typed identity and serialized v2 transactions

- **Status**: Accepted
- **Date**: 2026-10-07
- **Area**: core persistence / favorites / shared frontend API
- **Related**: [Favorites archive](../../openspec/changes/archive/2026-10-07-workspace-favorites-navigation/), [ADR-0078](0078-hotlist-favorites-use-a-separate-immediate-write-store.md), [ADR-0113](0113-saved-connection-records-use-stable-ids.md), ADR-0120

## Context

Name-addressed upsert loses a saved folder when another folder has the same
basename. Sequential reload-before-save also cannot protect simultaneous
writers or a dirty editor after another process changes the store. Remote mount
paths change across reconnects. Desktop, CLI and TUI need one identity and
persistence contract that preserves existing user data.

## Decision

Keep ADR-0078's separate core-owned `hotlist.toml` and immediate durable saving,
but amend its name identity and single-writer assumptions. Address records and
one-level groups by stable opaque IDs. Labels may repeat; local targets retain
lossless path components and remote targets retain a saved connection ID plus
provider-relative folder. Add of an existing typed target returns the first
saved record unchanged; migrated same-target aliases remain independent records.

Serialize cooperating writers across the complete reload/validate/mutate/publish
transaction with an OS lock and bounded wait outside the workspace mutex. Use
an exclusively created temporary sibling, synchronize it and atomically replace
the document. Publish live observations only after durable success. Explicit
edit/remove/reorder/group/Undo carries the revision the editor observed, including
dirty group drafts even when parent observations refresh. Revision tokens include
validated-content identity so manual edits cannot evade conflict detection by
retaining a numeric counter. Keep only bounded workspace-local metadata Undo.

Use a bounded validated v2 schema, preserving versionless/v1 data through locked
migration and an exclusive recoverable original-byte backup before publication.
Retain ambiguous legacy routes for explicit repair. Load/refresh errors keep the
last valid cache and disable mutations until recovery; search never rereads the
store. API 0.2.0 introduces paged typed records and coordinated bundled consumers.

## Alternatives considered

- **Unique names or generated suffixes** — retain mutable labels as identity and
  obscure distinct targets; rejected.
- **Reload then atomic rename without a lock** — prevents torn documents but
  loses updates between simultaneous read/modify/write processes; rejected.
- **Session/settings persistence** — mixes durable shared shortcuts with pane
  restoration or application preferences; ADR-0078's separation remains.
- **Stable typed records and serialized revisions** — chosen because identity,
  conflict refusal and migration are shared domain rules across every frontend.

## Consequences

### Positive

- Duplicate labels, connection renames and runtime mount changes retain identity.
- Cooperating writers and stale editors cannot silently overwrite newer metadata.
- Failed saves/migrations preserve prior data; shortcuts never rename/delete
  target folders.

### Negative

- Store/API compatibility changes require rebuilding bundled consumers together.
- Downgrading requires explicit v1 backup restoration, losing later metadata.
- External text editors do not honor the writer lock; refresh/conflict handling
  remains necessary and is not universal synchronization.

### Neutral

- IDs represent shortcut records, not filesystem objects that follow moves.
- Store bounds, lock timing, examples and rollback details remain in the storage
  guide and archived design rather than being duplicated as policy here.

## References

- [Archived design and deltas](../../openspec/changes/archive/2026-10-07-workspace-favorites-navigation/)
- [Favorites storage and rollback](../favorites-store.md)
- [Promoted store spec](../../openspec/specs/hotlist-store/spec.md)
- [Folder navigation boundary](0120-core-owns-bounded-folder-navigation-and-captured-intents.md)
