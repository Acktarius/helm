# Design: f75-local-copy-fast-path

## Context

Measured (F75): engine large-file copy ~20% of native `cp` on local ext4 —
userspace ReadHandle→WriteHandle bounce vs in-kernel copy. The §3 budget (≥95% of
native, large files) is enforced by the soak copy-tree gate and is red-by-design
since 2026-08-07. Existing contracts that must survive: streaming staged writes
with atomic publish (vfs-write, local-provider), every operation through the VFS
(operation-engine), pause/cancel bounded delay via `Control` checks per chunk,
fault injection through FakeVfs's generic path. Full rationale:
`.forge/sessions/20260808T112149Z-f75-local-copy-fast-path-fb2610/brainstorm/`.

## Goals / Non-Goals

**Goals:**
- Large-file engine/native throughput ratio ≥ 0.95 on the calibration host (the
  soak gate), via an in-kernel fast path.
- Zero weakening of staging/atomicity, pause/cancel/progress, capability honesty,
  or fault-injection coverage.

**Non-Goals:**
- Small-file aggregate throughput (F74 — per-entry queue overhead, separate).
- Cross-provider/server-side copies (SFTP↔SFTP), archive providers.
- Watch pipeline memory (F77 — separate change).

## Decisions

1. **Optional provider hook + capability flag, engine-negotiated per item.** The
   trait default is unsupported; `Capabilities` advertises it; the mounted facade
   stays path-honest (a mount only claims what its backing provider claims).
   Rejected: `std::fs::copy` per item (invisible strategy, loses staging and
   control); larger chunks (userspace bounce has a measured ceiling ~6x below
   native); a copy strategy chosen inside the engine by provider type sniffing
   (violates capability honesty — the provider declares, the engine consults).
2. **Fast path targets the staged temp, not the destination.** The provider's
   fast-copy writes into the same tagged staging artefact the streaming path
   uses; publish stays the one atomic rename. Never-observable-incomplete and
   crash-recovery semantics are therefore identical on both paths, and the
   conformance suite can assert it.
3. **Bounded segments with per-segment `Control` checks** (~64–128 MiB per
   segment, exact number benchmarked at implement time). Pause/cancel bounded
   delay holds; progress events keep their cadence. Rejected: one unbounded
   syscall per file (a 100 GB file would lock out cancel for minutes).
4. **Fallback is silent, per item, once.** EXDEV (cross-device), unsupported,
   or any fast-path runtime error → generic chunk loop for that item. Fallback
   is not a job error and not user-visible beyond debug detail; a fast path that
   can fail loudly would make capability negotiation a user-facing lottery.
5. **FakeVfs stays generic-only.** Every fault schedule keeps meaning what it
   meant. A testkit observation knob (which path ran per item) makes negotiation
   and fallback assertable without faking the fast path itself.
6. **The gate defines done** (ADR-0063/0064): acceptance is the soak copy-tree
   smoke large-file ratio ≥ 0.95 on the calibration host, evidence recorded in
   `docs/soak.md`, F75 resolved. The 0.95 floor does not move.

## Risks / Trade-offs

- [Platform APIs differ in progress granularity (CopyFileExW callback vs
  copy_file_range loop)] → the trait shape is segment-driven; Windows adapts the
  callback to segment accounting. Non-Linux paths are compile-checked in CI
  matrix and conformance-tested where the OS runs.
- [Reflink success makes "throughput" look infinite and could mask real copy
  regressions in the gate] → the soak scenario records which mechanism ran
  (reflink vs range-copy vs fallback) in its note; calibration entries name it.
- [Staged-temp fast copy needs the write-tagging contract (vfs-write "A caller
  may tag a write")] → reuse the existing tag mechanism; if the fast path cannot
  honor tagging on some platform, that platform falls back (decision 4) rather
  than bending the contract.
- [Segment size trades throughput vs cancel latency] → benchmark at implement
  time on the calibration host; record the chosen size and its measured basis in
  the module docs (ADR-0064 discipline).

## Migration Plan

Additive trait method with a default — no provider outside `LocalProvider`
changes. No wire, storage, or frontend changes. Rollback = removing the
capability advertisement (engine then never negotiates the fast path).

## Open Questions

None blocking. Segment size and the reflink-first order are implement-time
measurements with documented bases, not design unknowns.
