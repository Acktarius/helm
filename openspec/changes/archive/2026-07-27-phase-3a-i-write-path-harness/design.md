## Context

`VfsProvider` declares `write`, `read`, `mkdir`, `delete` and `rename`, all defaulting to
`Unsupported`; `Capabilities` carries a flag per operation. Neither `LocalProvider` (read-only:
`list`, `metadata`, `watch`) nor `FakeVfs` (910 lines, read-only) implements any of them.
`helm-ops` is a 41-line error skeleton. `helm-testkit`'s fault injection is
`Fault::Error(VfsError)` keyed by path — every call on that path fails identically — and there
is no crash simulation.

Phase 1's read path is thorough and its patterns are worth following: streaming listings,
`VfsName` carrying exact OS bytes with a lossy display projection (ADR-0006), a hostile-filename
fixture library, and a sync object-safe trait with the engine owning threads (ADR-0005).

## Goals / Non-Goals

**Goals**

- A write-side contract precise enough that `FakeVfs` and `LocalProvider` cannot legitimately
  disagree, and that Phases 4–5 can implement for archives and remotes.
- An instrument that can fail an operation at a chosen call, byte, or instant — deterministically.
- The substrate for asserting what a crash leaves behind.
- Every operation drivable from `helm-cli` (P2).

**Non-Goals**

- The operation engine, queue, progress, cancellation, pre-scan, conflict policy, fast paths,
  trash, F5–F8 (all 3A-ii). The queue UI (3B).
- Archive and remote providers (Phases 4–5), though the contract settled here is what they will
  implement.
- Full §8.1 crash-safety machinery — kill-at-every-persisted-checkpoint needs the persisted
  queue, which 3A-ii introduces. See decision 6.

## Decisions

1. **Write and read stay handle-based** (`AsyncWriteHandle` / `AsyncReadHandle`), as the trait
   already declares. A copy must stream, an operation cancellable mid-file cannot be one
   blocking call, and "fail after N bytes" is meaningless against a call that either happens or
   does not. The handles are where fault injection and crash simulation attach.

2. **Atomic publish belongs to the provider, not the engine.** The trait documents it as a
   requirement: a destination MUST NOT be observable at its final name until content is complete
   and flushed. Rejected: engine-orchestrated temp-then-rename — the temp must share a filesystem
   with the destination and only the provider knows that; an archive provider rewrites a central
   directory and an SFTP provider may use a server-side rename, so a single engine recipe would
   be wrong for both. The engine receives a *guarantee*, not a procedure.

3. **A provider that cannot publish atomically declares it** through `Capabilities`, and callers
   degrade visibly. Rejected: assuming atomicity universally — the failure mode is a silent
   partial file at its final name, the exact class this phase exists to prevent.

4. **Faults become a schedule keyed by (path, operation kind)**: fail after *N* calls, fail after
   *N* bytes, short write accepting fewer bytes than offered, and injected latency. Two
   properties matter more than the variant list. **Deterministic** — same firing point every run;
   Phase 2A removed five wall-clock-triggered flakes and a flaky crash-safety suite is worse than
   none, because it gets ignored. **Composable** — 3A-ii's matrix will want "fail the second
   write of the fourth file", so faults are expressed against a sequence, not a single call.

5. **Injected latency is `TestClock`-driven**, never wall time (`AGENTS.md`: assert work, not
   wall-clock).

6. **Crash simulation in this change is "abandon an in-flight write at a chosen instant, then
   inspect the medium"** — exact and deterministic for `FakeVfs`, a real temp directory inspected
   after an abandoned handle for `LocalProvider`. Deliberately narrower than §8.1's full promise,
   and the specs say so rather than describing a foundation as a finished building.

7. **One conformance suite, run against every provider**, rather than per-provider test sets.
   This is the change's most consequential structural decision: a semantic `FakeVfs` implements
   differently from `LocalProvider` yields an engine that passes every fake test and corrupts
   real files — a defect that survives longest precisely because the fast tests are green. The
   suite is parameterised over a provider factory and both are registered.

8. **Hostile filenames are written, not only read.** The Phase-1 library (unicode normalisation
   pairs, emoji, newlines, trailing dots and spaces, reserved Windows names, case-collision
   pairs) has so far only been listed. Creating them is a different problem: a name that lists
   fine may be uncreatable, or may collide on a case-insensitive filesystem. Per-OS
   applicability flags already exist and are reused.

## Risks / Trade-offs

- [A semantic divergence between the two providers produces an engine that passes fake tests and
  corrupts real files] → decision 7: one suite, both providers, in the real-FS CI matrix.
- [Cross-platform write semantics genuinely differ — case-insensitivity, rename-over-existing,
  reserved names, path length] → the conformance suite encodes expected behaviour per OS rather
  than pretending it is uniform; divergences become documented requirements, not surprises.
- [`FakeVfs` is already 910 lines and gains writes plus a fault scheduler] → split into modules;
  the seam will be clearer once the conformance suite exists, so the split is a task, not a
  guess made now.
- [Real-disk tests are slower and can leak state] → every real-FS test confines itself to a
  `tempfile` directory and cleans up; `FakeVfs` remains the default for logic, real disks
  validate the provider (`AGENTS.md`).
- [Atomic publish via temp+rename changes inode/permission behaviour versus writing in place]
  → documented on the trait; a caller needing in-place semantics must have a stated way to ask,
  or the contract is incomplete. Worth settling in this change rather than discovering in 3A-ii.

## Migration Plan

Additive: nothing today calls the write methods, so no consumer breaks. Sequenced so each step
is independently green: trait semantics and `Capabilities` obligations → `FakeVfs` write side →
fault scheduler → crash substrate → conformance suite (fake only) → `LocalProvider` write side →
conformance suite runs against both → hostile-name write coverage → `helm-cli` subcommands → CI
matrix. Rollback is `git revert`; there is no persisted state or external contract.

## Open Questions

None blocking. Whether `FakeVfs` splits into modules is deliberately deferred to the task that
does the work, when the seam is visible rather than guessed.
