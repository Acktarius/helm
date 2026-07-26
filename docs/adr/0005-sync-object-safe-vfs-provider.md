# 0005. `VfsProvider` is sync and object-safe; the engine owns threading

- **Status**: Accepted
- **Date**: 2026-07-26
- **Area**: helm-vfs / provider boundary
- **Related**: openspec/changes/archive/2026-07-26-phase-1-vfs-listing/, ADR-0006, ADR-0007

## Context

Every data path in Helm goes through `VfsProvider` — local disk now, archives (Phase 4)
and SFTP/SMB (Phase 5) later. Whether that trait is sync or async is decided once: it
appears in every provider signature and is expensive to change after providers exist.
Local disk I/O is blocking; network providers are not. P1 independently forbids the API
surface ever blocking on I/O.

## Decision

`VfsProvider` is a **synchronous, object-safe** trait. Providers perform blocking I/O on
the calling thread; the **listing engine owns the worker threads** and carries streaming
listings and watch events across channels, so no command or query ever blocks on I/O.
`VPath` → provider resolution goes through a **`MountTable`** with longest-prefix
matching (Unix mounts `/`; Windows mounts each drive at `/<letter>`). Archives and remote
hosts join later by **registering a mount, not by widening the trait**.

## Alternatives considered

- **Async trait** — rejected: `async_trait` boxing on every call plus object-safety
  friction, infecting the entire provider surface for one future provider class, while
  local disk I/O stays blocking regardless.
- **Hybrid sync/async facade** — rejected: two contracts to keep correct and twice the
  test surface, for no present gain.
- **Chosen — sync trait + engine-owned threads** — providers stay trivially testable and
  object-safe; all concurrency policy lives in one place.

## Consequences

### Positive
- Providers are simple to write and test; `FakeVfs` is a plain in-memory struct.
- Concurrency, cancellation, and debounce policy are centralized in the engine rather
  than reimplemented per provider.

### Negative
- A network provider (Phase 5 SFTP/SMB) consumes a **thread per in-flight call** rather
  than a task; connection pooling and deadlines become the engine's and the remote
  layer's responsibility. **Revisit before the SFTP provider lands** — if thread-per-call
  proves untenable at Phase 5 concurrency, that is a superseding ADR, and it is far
  cheaper to discover during the R1 spike than after two providers ship.

### Neutral
- `MountTable` carries exactly one mount today, but the resolution path is exercised
  from day 1, so archives and remote do not debut on untested plumbing.

## References

- Archive: `openspec/changes/archive/2026-07-26-phase-1-vfs-listing/`
- Specs: `openspec/specs/vfs-provider/`, `openspec/specs/local-provider/`
- [ARCHITECTURE.md](../ARCHITECTURE.md) §5.2
