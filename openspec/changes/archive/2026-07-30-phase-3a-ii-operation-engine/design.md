## Context

Phase 3A-i finished the provider write path and stopped deliberately: streaming `WriteHandle` /
`ReadHandle`, atomic publish as a provider obligation (ADR-0012), a failed chunk terminal for
publication (ADR-0013), staging hidden behind the provider surface (ADR-0014), one conformance
suite over every implementation (ADR-0015), and a fault scheduler whose composition primitive —
"the second write of the fourth file" — was built for this change and has had no other caller
(ADR-0016).

Above that line there is nothing. `helm-ops` is `OpsError::Unimplemented`. `helm-core`'s registry
has no `file.*` command and a test that fails if one appears. `helm-api` has four `Command`
variants and two `Event` variants, all listing-shaped. `helm-cli` has five write subcommands that
reach `helm-vfs` directly through a documented layering breach whose stated expiry is this change.

Three constraints shape everything below.

**ADR-0004 / R8 — the core may be across a socket.** No callback, no handle, no shared memory, no
non-resumable event may enter `helm-api`. Conflict resolution is where this bites hardest: the
obvious design is a prompt closure the engine calls, and that design is unavailable.

**ADR-0002 — every payload is bounded.** A job over 300k files cannot answer a query with 300k
items any more than a listing query can return a whole directory.

**P4 — the harness must be able to falsify the claim.** The reason 3A-i was split out at all was
that an operation engine tested by a harness incapable of failing it would be data-safety theatre.
The matrix now exists; this change is the first thing obliged to run under it.

## Goals / Non-Goals

**Goals:**

- Copy, move, delete, rename and mkdir as queued jobs with pause, resume, cancel, and per-job and
  aggregate progress — over `VfsProvider`, so nothing here needs revisiting for archives or SFTP.
- A job never silently overwrites: pre-scan where prediction is possible, an explicit parked
  decision where it is not.
- A killed process resumes or rolls back, leaving no half-written file presented as complete and
  no orphan — including the staging artefacts a `SIGKILL` leaves that nothing can currently see.
- One event stream on the wire, with job events invalidation-shaped like the listing events beside
  them, so a dropped progress event stays recoverable.
- Every capability drivable from `helm-cli` (P2), and the layering exception closed.
- The fault matrix — ENOSPC, EACCES, torn writes, mid-job kill — asserting invariants, not
  asserting that functions were called.

**Non-Goals:**

- Trash. A three-OS platform matrix, orthogonal to engine correctness. Its absence is the reason
  `F8`/`Delete` stay unbound.
- Provider-negotiated fast paths (reflink/CoW, `copy_file_range`, same-device probing) and the
  ≥ 95%-of-`cp` throughput budget. This change defines the interface they optimise under.
- The queue UI — progress strip, job panel — which is Phase 3B. The desktop shell therefore stays
  write-free for one more phase.
- Resumable *within* a large file. A restart redoes the item in flight from its start; see the
  risks below, where this is stated rather than discovered.
- Undo. Multi-rename's single-step undo is Phase 6 and needs an inverse-operation model this
  change does not build.

## Decisions

### 1. The engine never sees the workspace; `helm-core` wires the two together

`helm-ops` depends on `helm-vfs` and `helm-api`; `helm-core` depends on `helm-ops`. The graph
stays acyclic and `helm-api` keeps its zero in-repo dependencies.

The engine is constructed with an **event sink** — an in-process `Fn(JobEvent) + Send + Sync`. It
knows nothing about panes, tabs, selection or the workspace bus. `helm-core` supplies a sink that
republishes into the existing bus, so the wire carries **one** event stream rather than two.

*Why not have the engine expose its own stream for frontends to consume directly?* Two streams
means every transport merges them, and a socket transport would have to interleave and re-sequence
two independent sources to keep events resumable. One bus, one ordering, one resume point.

*Why is an in-process callback acceptable when ADR-0004 forbids callbacks?* The prohibition is on
`helm-api` — the wire. `helm-ops → helm-core` is a compile-time link inside one process by
construction; the boundary a socket might cut is above both.

### 2. A job is one user action; an item is one entry; the item boundary is the checkpoint

`F5` over 300 selected files is **one job** with 300 items, not 300 jobs. Aggregate progress is
therefore a property of the job, and cancel means what a user means by it.

A **checkpoint is an item boundary** — not a chunk boundary — and this is forced rather than
chosen. ADR-0012 makes each item's publish atomic, so "item N is complete" is already a durable,
crash-consistent fact the provider guarantees; recording it costs one journal append. A chunk-level
checkpoint would need a resumable partial write, and ADR-0013 says the opposite: a failed chunk
poisons the handle and there is no partial file to resume into. Checkpointing at chunk granularity
would be recording a position no one can seek back to.

The consequence is stated plainly here and in the risks: resume redoes the in-flight item from
byte zero.

### 3. The journal is append-only, fsynced at checkpoints, and torn tails are discarded

One file per queue, JSON Lines, a version record first. Records: job submitted (with its plan
summary), item started (destination + staging tag), item completed, item failed, job terminal
state. `fsync` after each checkpoint record.

Append-only means the only corruption a crash can produce is a torn final line. Recovery reads
until parse failure and discards the remainder — the standard recovery, and the reason the format
is line-oriented rather than a single re-serialised document that a crash could truncate into
something that still parses as valid but wrong.

JSON Lines over a compact binary format: `serde` is already in the tree, and a queue journal is
something a user will be asked to send us when a copy goes wrong. A format that `cat` explains is
worth more here than the bytes it costs.

The engine is constructed with a journal path. Choosing it is the frontend's business — tests point
it at a tempdir, `helm-cli` takes a flag. That keeps a platform data-directory dependency out of a
crate whose correctness has nothing to do with where files live.

### 4. Orphan recovery is a provider obligation, given a tag the engine chose in advance

`LocalProvider` stages as `.helm-staging.<pid>.<counter>` beside the destination and hides the name
from its own `list` (ADR-0014). A `SIGKILL` therefore leaves a file that **nothing in the system can
observe** — not the engine, which cannot list it; not the provider, which cannot tell a live write
from a dead one without cross-process liveness checks that are platform-specific and racy under PID
reuse.

So: `WriteOptions` gains `staging_tag: Option<String>`. The engine journals `(destination, tag)`
and fsyncs **before** creating the handle, then passes the tag into `write`. Recovery calls
`VfsProvider::discard_incomplete(&destination, tag)` — default implementation a no-op, since a
provider that does not stage has nothing to discard.

*Why the tag comes from the engine rather than being read off the handle:* a token read from the
handle can only be journaled after the handle exists, and the handle's creation is what creates the
staging file. That leaves a window — small, real, and precisely the window a crash test would find.
An engine-chosen tag journaled first has no window.

*Why this belongs in the provider rather than the engine deleting files it recognises:* it is
ADR-0012's argument unchanged. The engine knowing that `LocalProvider` prefixes with
`.helm-staging.` is the engine knowing a recipe; the next provider stages differently or not at
all. `WriteOptions` was an empty struct, which is what a type designed to grow looks like.

### 5. A conflict parks the job; the resolution arrives as a command

The engine cannot ask. There is no channel from a core that might be across a socket back to a
frontend except the event stream, and an event is not a question.

So a job that meets an unpredicted collision transitions to `AwaitingDecision`, records the
conflict, and emits `JobUpdated`. The frontend re-queries, sees the conflict, and sends
`Command::ResolveConflict { job, decision, apply_to_all }`. The engine resumes. A frontend that
crashes mid-decision reconnects, re-queries, and finds the job still parked — because the parked
state is journaled, not held in a closure that died with the caller.

This is slower and wordier than a callback, and it is the only shape that survives ADR-0004. It is
also, incidentally, the shape that makes a parked job *visible* rather than a UI thread blocked
inside a prompt.

### 6. Every job carries a conflict policy, and `Ask` is one of five — not the default everywhere

`ConflictPolicy::{ Ask, Overwrite, Skip, Rename, Fail }`, chosen by the submitter.

A GUI submits `Ask`. `helm-cli` defaults to **`Fail`** and takes a flag to choose otherwise: a
non-interactive caller that submits `Ask` parks forever, and a CLI that defaults to `Skip` silently
does less than it was told to. Failing loudly is the only default that cannot lose a user's
expectation.

`Rename` resolves by the provider's own naming, deterministically (`name (2).txt`, then
`name (3).txt`), so a scripted run is reproducible.

### 7. Per-item failure records and continues; the job's terminal state says which happened

One EACCES in 300 files stops the other 299 only if the caller asked for that. Default is
`ErrorPolicy::Continue`: the item is recorded, the job proceeds, and it ends
`CompletedWithErrors` rather than `Completed` — two distinct terminal states, because a caller that
cannot tell them apart will report success.

Failures are queryable through a **bounded window** (`Query::JobErrors { job, offset, len }`),
ADR-0002 applying to job payloads exactly as it does to listings.

ENOSPC is not special-cased. A full disk under `Continue` produces a fast storm of identical
failures, which is noisy and harmless; `ErrorPolicy::Stop` exists for callers who would rather stop.
Special-casing it would mean the engine deciding which errors are "really" fatal, which is a policy
question the caller owns.

### 8. Progress emission is deterministic and clock-free; coalescing happens at the bridge

The engine emits on item completion and on crossing byte thresholds. No timer, no clock: a 4 GB
copy emitting per 64 KiB chunk would produce 65 000 events, and a *time*-based throttle inside the
engine would make its output depend on how fast the test machine is — the exact property that makes
a test flaky and an assertion meaningless.

Time-based coalescing is real and belongs to `helm-core`'s bridge, where the `Clock` trait and its
deterministic test double already live. The engine reports the truth; the bridge decides how often
the wire hears about it.

### 9. Move is rename-then-fall-back, not a device probe

`move` attempts `rename` and falls back to copy-then-delete when the provider reports the
cross-device shape. This is not the deferred fast path: a rename preserves inode identity,
hardlinks and timestamps, so it is the *correct* implementation of move rather than an optimisation
of it. What is deferred is *predicting* the outcome by comparing device ids — we try, and we handle
the answer.

Copy-then-delete deletes only after the copy is published, and only that item. A cross-device move
interrupted mid-way therefore leaves the source intact, which is the safe direction to fail in.

### 10. `Workspace::subscribe()` replaces `Workspace::events()`

FINDING-2 in full: `events()` returns `&Receiver<TaggedEvent>` — borrowed from the workspace,
`Send` but not `Sync`, not cloneable. A consumer can hold the workspace shared *or* pump its events,
never both. `helm-cli watch` does not notice because it owns the workspace on one thread and does
nothing else; `helm-desktop` noticed, and pays a 16 ms polling loop for it.

`subscribe()` returns an owned `EventSubscription` that can move to another thread. The bus keeps
ownership of its sender side; the subscription owns its receiver half.

Doing this here rather than in 3B is not tidiness. Job progress is heavier traffic than directory
invalidation by an order of magnitude, and ADR-0004's serve loop must pump events to a socket while
answering queries on the same workspace — the identical requirement, sharper. Fixing it once beats
working around it twice.

### 11. The desktop shell stays write-free; `helm-cli` is this phase's driver

`file.*` commands are registered in core and bound in the default keymap, and `helm-desktop` still
refuses to dispatch them. Its guard test is re-anchored from "until Phase 3A-ii" to "until the queue
UI in Phase 3B", not deleted.

The reason is the same one `file-panel`'s spec already gives for the inverse case: a shell that
starts a job it cannot show progress for, and parks on a conflict it cannot display, is worse than
one that does not start it. The engine is fully exercised through `helm-cli`, which is what P2 is
for.

## Risks / Trade-offs

**Resume restarts the in-flight item from zero** → A kill 3.9 GB into a 4 GB file redoes all 4 GB.
Accepted, and stated in the spec rather than discovered by a user: chunk-level resume needs a
resume-offset in the write contract that ADR-0013 deliberately does not offer. Phase 5's resumable
SFTP transfer will need exactly that, and is the right place to design it — against a real
network, not speculatively here.

**The journal itself needs disk** → ENOSPC while journaling is the one failure that can lose the
queue. Mitigated by keeping records small and fixed-shape, and by treating a journal write failure
as fatal to the job it describes: the engine stops rather than proceeding un-journaled, because an
un-journaled item is an item that recovery will not clean up. Tested under injected ENOSPC.

**Pre-scan is a snapshot; the filesystem moves under it** → A destination that did not exist at
scan time may exist at write time. Handled by never trusting the scan as authority: the collision
check happens at write time too, and pre-scan is an optimisation that lets most decisions be made
up front. A design that resolved conflicts only from the scan would be a TOCTOU hole.

**`SIGKILL` and panic are different crashes** → A panic unwinds and runs `WriteHandle::Drop`,
which abandons cleanly; a `SIGKILL` does not. Only the second leaves the orphan that decision 4
exists for, and it is the one the crash tests must actually produce — a test that simulates a crash
by panicking would pass while proving nothing about the case that matters.

**Cross-provider move has no atomic form** → Copy-then-delete across a provider boundary can fail
between the two, leaving the source present and a complete copy at the destination. The safe
direction, and made explicit: the spec says a failed move never destroys the source, and does not
claim the destination is clean.

**Cancel latency is bounded by one chunk** → Control state is checked at chunk and item boundaries,
so cancelling during a 64 KiB write waits for that write. Acceptable; the alternative is
interrupting a write mid-syscall, which is how orphans are made.

**`helm-ops` is where a coverage gap means an unproven safety claim** → Gated at 90% in CI, the
same floor `helm-core` and `helm-vfs` carry, with mutation testing on the queue and journal paths
specifically. The lesson from 3A-i is on record: two redundant guards masked each other and the
suite was green throughout.

**Eight capabilities change at once** → Large, and the reason is that three separate guard tests
currently encode "not yet" as an assertion. Each must be flipped deliberately. The mitigation is
sequencing: the engine and its journal land and are proven under fault before any command is
registered or any key is bound, so a green wire surface never precedes a green engine.

## Migration Plan

In-repo consumers only; nothing is published.

1. `helm-vfs` gains `WriteOptions::staging_tag` (additive, `Option`) and
   `VfsProvider::discard_incomplete` (default no-op). No existing caller changes.
2. `helm-ops` is built and proven standalone against `FakeVfs` and `LocalProvider`, including the
   fault matrix and crash/restart, before anything depends on it.
3. `helm-api` gains the job surface; the schema snapshot bumps to v3 in one deliberate commit.
4. `helm-core` gains the engine handle, the bridge, `subscribe()`, and the `file.*` commands.
   `events()` is removed in the same commit that adds `subscribe()` — a deprecation window has no
   value with two in-repo callers and would leave the FINDING-2 workaround alive.
5. `helm-cli` write subcommands are re-pointed at the engine, keeping their surface; job
   subcommands are added; the layering-exception comment is deleted.
6. `helm-desktop` migrates to `subscribe()` and deletes its polling loop. Its write guard is
   re-anchored to Phase 3B.

Rollback is `git revert` of the merge; no persisted user state predates this change, so a journal
left by a reverted build has no reader to confuse.

## Open Questions

- **Where does the journal live by default for a real user?** Deferred deliberately: the engine
  takes a path, and the frontend that first needs a default is the desktop shell in Phase 3B, which
  is also when a platform data-directory dependency becomes worth adding to `helm-platform`.
  `helm-cli` takes an explicit flag until then.
- **Should aggregate progress across concurrent jobs be a query or a computed client-side sum?** A
  query is one roundtrip and one bounded payload; a client sum needs every job's summary. Leaning
  query, but it is a wire addition that Phase 3B's UI is the real customer for, and adding it
  before that customer exists risks guessing its shape.
- **Max concurrent running jobs defaults to 1.** Concurrent writes to one spindle fight; concurrent
  writes to two mounts do not. The right default is provider-aware and needs the Phase-5 locations
  model to express. One is the honest default until then, and the field exists so raising it later
  is configuration rather than redesign.
