# 0065. Local same-provider fast copy via kernel mechanisms

- **Status**: Accepted
- **Date**: 2026-08-08
- **OpenSpec**: `openspec/changes/archive/2026-08-08-f75-local-copy-fast-path/`

## Context

ARCHITECTURE §3 requires local large-file copy throughput ≥ 95% of native
`cp` / Explorer. The operation engine’s generic streaming loop (userspace
`ReadHandle` / `WriteHandle` chunks with per-chunk journaling ceremony)
measured ~10–20% of `cp` on ext4 (finding F75). Provider-negotiated fast
paths were deferred in MVP Phase 3; the soak `copy-tree` large-file gate
correctly failed until one landed. ADR-0064 forbids lowering the 0.95 floor
to hide the gap.

## Decision

1. **`VfsProvider` gains an optional `fast_copy` operation** (default
   unsupported), advertised on `Capabilities`, path-honest through mounts.
2. **`LocalProvider` implements it** with platform kernel mechanisms in
   bounded segments into the **same staged artefact** as streaming writes,
   then atomic rename: Linux `FICLONE` then `copy_file_range`; macOS/Windows
   cfg equivalents. Mechanism is reported for soak notes.
3. **The engine negotiates per item**: attempt fast copy when not forced off;
   on a **typed** fallback signal (`Unsupported("fast_copy")`, `CrossDevice`,
   `FastCopyFallback`) fall through to the generic loop **once**, silently.
   Interrupt/cancel must not look like fallback. Pause/cancel/progress use
   per-segment control checks.
4. **Soak honesty**: gate stays at 0.95; smoke large-file mix is multi-MiB so
   the ratio measures bytes, not per-item overhead; gated pair runs before
   the whole-forest pair; JSONL notes record the mechanism used.

## Consequences

- §3 large-file budget is measurable-green on the calibration host without
  weakening ADR-0064.
- FakeVfs / archives / SFTP stay generic-only; conformance skips fast-copy
  cases by capability.
- Crash-simulation product loops that need an in-flight staging orphan force
  `HELM_COPY_FORCE_FALLBACK` so abort-after-bytes can land mid-streaming write.
- Same-device rename and further CoW specializations remain follow-ups under
  the same negotiation shape.
