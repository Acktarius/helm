# 0116. Atomic publish without a per-file data sync

- **Status**: Accepted
- **Date**: 2026-09-26
- **OpenSpec**: `openspec/changes/archive/2026-09-28-copy-engine-throughput/`
- **Related**: ADR-0012 (atomic publish is a provider obligation), ADR-0021 (checkpoint is the item boundary, amended 2026-09-26), ADR-0065 (local same-provider fast copy)

## Context

Copying many small files ran at about a fifth of native speed on Windows
(135k files in ~9 minutes where robocopy needs under two). Measured on
5000 × 5 KB files, the dominant per-file cost was a `sync_all` of every
published file before its rename: the local streaming publish and the Windows
copy path forced file data to stable storage, the Linux (`copy_file_range`,
`FICLONE`) and macOS (`clonefile`) fast paths already did not. Removing it
roughly halved per-file time on NTFS. The atomic staged rename (ADR-0012) is
what guarantees that no reader ever sees a partial file under its final name;
the data sync bought only power-loss durability of files published moments
before the loss — which native copy tools (`cp`, Explorer, robocopy) do not
provide either, and which the crash-simulation capability already states is
out of scope.

## Decision

- A provider publishes a staged write by atomic rename **without** forcing the
  file data to stable storage first. Content must be complete and flushed from
  the writer's own buffers; durability of a just-published destination against
  power loss is not part of the publish obligation (vfs-write, "A destination
  is never observable before it is complete", as modified by this change).
- This applies uniformly: the local streaming path, every fast-copy mechanism,
  and every platform.
- The queue journal keeps its own durability rules (ADR-0021): staging tags are
  made durable before any write handle exists (per item or per batch), so a
  killed process still leaves nothing recovery cannot find.

## Alternatives considered

- **Keep the per-file sync** — rejected: halves small-file throughput on NTFS
  for a guarantee native tools do not give and the product never claimed.
- **A "safe copy" setting (sync each file), off by default** — rejected (YAGNI):
  nobody asked for it, and a default-off knob would leave the common path
  exactly as decided here.
- **Sync in batches (fsync N files, then rename)** — rejected: still pays a sync
  per file on most filesystems and complicates publish for no stated need.

## Consequences

### Positive
- Small-file copy on Windows went from ~250 to ~1300 files/s together with the
  rest of copy-engine-throughput; the soak whole-forest ratio vs robocopy moved
  from informational to gated (≥ 0.8) and measures above 1.0 on the reference
  Windows host.
- One publish rule on every platform instead of a Linux/Windows split.

### Negative
- After a power loss (not a process kill), a file published moments before may
  be empty or truncated under its final name — the same exposure as native
  copy tools. A process crash or kill still never exposes a partial file.

### Neutral
- The kill-at-every-checkpoint crash simulation is unaffected: it models
  process death, where the page cache survives.

## References

- Change: `openspec/changes/archive/2026-09-28-copy-engine-throughput/` (proposal, design §D1)
- Specs: `openspec/specs/vfs-write/spec.md`, `openspec/specs/local-provider/spec.md`, `openspec/specs/crash-simulation/spec.md`
