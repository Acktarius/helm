## Why

Phase 3 promises copy, move, delete, conflict resolution and crash safety — but **the
filesystem write path does not exist**. `VfsProvider::{write, read, mkdir, delete, rename}` are
declared on the trait, flagged in `Capabilities`, and implemented by neither `LocalProvider` nor
`FakeVfs`. Phase 1 built a thorough read path and stopped.

The harness gap matters more. `ARCHITECTURE.md` §8.1 promises fault injection able to express
"`EACCES` on the third write, `ENOSPC` at byte 1 GB, torn/partial writes" and crash-safety
simulation; what exists is a single `Fault::Error(VfsError)` per path, all-or-nothing, with no
crash simulation at all. The operation engine's entire value is behaviour **under failure** —
a cancelled copy leaving no orphan, a killed job rolling back — and that is provable only by an
instrument that can inject a failure at a chosen instant.

Building the engine first would mean writing its data-safety tests against a harness incapable
of failing them. Phase 2A's recurring defect was tests asserting the right property about the
wrong *subject*; the equivalent here is invariants resting on tests that cannot fail, which is
discovered when a user loses files.

## What Changes

- **`VfsProvider` write-side semantics settled and documented on the trait** — atomicity,
  overwrite behaviour, error taxonomy, and what each `Capabilities` flag obliges. Two providers
  must agree on these, and Phases 4 and 5 will implement them for archives and remotes.
- **Atomic publish is a provider promise**: a destination MUST NOT be visible at its final name
  until its content is complete and flushed (`ARCHITECTURE.md` §8.5). The provider owns the
  mechanism — only it knows where a same-filesystem temp lives — and a provider that cannot
  offer it MUST say so through `Capabilities` rather than let callers assume.
- **`LocalProvider` implements the write side**: `write`, `read`, `mkdir`, `delete` (both
  `DeleteMode`s), `rename`, with honest capability reporting, Windows long paths, and the
  hostile-filename library exercised on write rather than only on read.
- **`FakeVfs` implements the same operations in memory**, deterministic and identical across
  platforms.
- **Fault injection becomes a schedule, not a flag** — fail after *N* calls, fail after *N*
  bytes, short write, injected latency — scoped per path **and** per operation kind, deterministic
  in firing point and composable across a sequence of operations.
- **Crash simulation substrate**: abandon a write at a chosen instant and inspect what survived
  on the medium, so a test can assert what a crash would have left behind.
- **One conformance suite run against both providers**, rather than parallel test sets.
- `helm-cli` grows the subcommands that prove each operation end-to-end, per P2.

Deliberately **not** in this change: the job queue, progress, pause/resume/cancel, pre-scan,
conflict policy, fast paths (reflink, `copy_file_range`), trash, and the F5–F8 commands. Those
are 3A-ii, built against this harness. The queue UI is 3B.

## Capabilities

### New Capabilities

- `vfs-write`: the write-side provider contract — operations, atomic publish, overwrite and
  error semantics, capability honesty, and the requirement that one conformance suite covers
  every implementation.
- `fault-injection`: scheduled, deterministic, composable faults over provider operations.
- `crash-simulation`: abandoning an in-flight write at a chosen instant and inspecting the
  resulting medium state.

### Modified Capabilities

- `vfs-provider`: write-side methods gain normative semantics rather than defaulting to
  `Unsupported` with no contract; `Capabilities` flags become obligations.
- `local-provider`: implements the write side against a real filesystem, including hostile
  names and Windows long paths.
- `fake-vfs-harness`: implements the write side in memory and hosts the fault scheduler.
- `helm-cli-ls`: subcommands exercising each write operation headless.
- `ci-reliability`: the conformance suite joins the real-filesystem matrix, so a semantic that
  diverges between providers fails CI rather than surfacing as corruption later.

## Impact

- Crates: `helm-vfs` (write-side trait semantics + `LocalProvider`), `helm-testkit` (write side,
  fault scheduler, crash substrate — likely a module split, it is already 910 lines),
  `apps/helm-cli` (new subcommands). `helm-core` and `helm-api` untouched; `helm-ops` stays the
  41-line skeleton until 3A-ii.
- No new runtime dependencies expected. `tempfile` is already a dev-dependency where needed.
- CI: the conformance suite runs on all three OSes; hostile-name write coverage joins the
  existing real-FS matrix.
- **This change writes to real filesystems for the first time.** Every real-disk test must
  confine itself to a temp directory and clean up, and no test may depend on a path outside one.

## Decision record

This change is recorded as five ADRs:

- ADR-0012 (`docs/adr/0012-atomic-publish-is-a-provider-obligation.md`) — atomic publish is a
  provider obligation, never an engine recipe.
- ADR-0013 (`docs/adr/0013-a-failed-chunk-is-terminal-for-publication.md`) — a failed chunk is
  terminal for publication, enforced at the handle.
- ADR-0014 (`docs/adr/0014-staging-is-hidden-behind-the-provider-surface.md`) — `LocalProvider`
  stages beside the destination and hides staging from its own surface.
- ADR-0015 (`docs/adr/0015-one-conformance-suite-over-every-provider.md`) — one conformance suite
  over every provider; platform differences are declared, not omitted.
- ADR-0016 (`docs/adr/0016-faults-are-scheduled-and-deterministic.md`) — faults are scheduled and
  deterministic; crash simulation is abandon-and-inspect.
