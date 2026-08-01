# 0030. Pack is a first-class job; format from destination extension

- **Status**: Accepted
- **Date**: 2026-08-01
- **Area**: helm-ops / helm-core / helm-vfs
- **Related**: openspec/changes/archive/2026-08-01-phase-4-archives-pack-7z-rar/, ADR-0012, ADR-0021, ADR-0022, ADR-0028, openspec/specs/archive-pack/spec.md, openspec/specs/operation-engine/spec.md

## Context

Slice (i) made zip/tar browsable and copyable via mounts, but creating a new
archive from a selection (TC Alt+F5) had no engine verb. Orchestrating
create-empty + mount + copy would split journal/cancel across multiple jobs.

## Decision

- Pack is `JobRequest::Pack { sources, destination }` — one queued job with the
  same lifecycle, conflict, progress, journal, and cancel contracts as copy.
- Destination filename extension selects among `.zip` / `.tar` / `.tar.gz` /
  `.tgz` only; unknown extensions fail before mutating the destination.
- `file.pack` (`NameArgs`) packs selection-or-cursor into the other pane’s cwd;
  default keymap binds `Alt+F5`. ConflictPolicy applies when the dest exists
  (overwrite = atomic replace of the whole archive).
- Publish uses provider `WriteOptions` including the journaled `staging_tag`
  (parity with copy) so mid-publish orphans are discardable on reopen.
- Packing as 7z/rar is out of scope; those formats are read-only mounts.

## Alternatives considered

- **Mount + copy orchestration** — rejected: weak cancel/journal story.
- **Shell out to system zip/tar** — rejected: fights P2 and FakeVfs testing.
- **Explicit format enum in args** — rejected: less TC-like than extension-from-name.

## Consequences

### Positive
- One product verb for pack; helm-cli / Alt+F5 share the engine path.
- Crash recovery can discard tagged pack staging like other writes.

### Negative
- Large packs rewrite a full archive blob (accepted for MVP).

### Neutral
- 7z/rar create remains deferred; browse/unpack use Enter + F5.

## References

- Archive: `openspec/changes/archive/2026-08-01-phase-4-archives-pack-7z-rar/`
- Specs: `openspec/specs/archive-pack/spec.md`, `openspec/specs/operation-engine/spec.md`
