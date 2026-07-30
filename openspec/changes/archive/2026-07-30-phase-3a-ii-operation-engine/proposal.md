## Why

Helm can list a directory, sort it, filter it, watch it, and render it at 60 fps — and it cannot
copy a file. Phase 3A-i built the provider write path (streaming handles, atomic publish, the
poison rule) and a fault scheduler expressly sized for this change's matrix; both have sat unused
for their actual purpose since the day they landed. `helm-ops` is still its Phase-0 skeleton: one
error enum, forty lines, `OpsError::Unimplemented`.

The gap is not merely a missing feature. Three separate places in the tree currently encode
"wait for 3A-ii" as an *assertion*: `helm-core` has a test that fails if any `file.*` command is
ever registered, `helm-desktop` has a test that fails if F5 ever becomes bound, and `helm-cli`'s
five write subcommands reach `helm-vfs` directly through a documented, deliberately visible
breach of the layering rule. Those three guards are the shape of the debt, and this change is
what discharges it.

## What Changes

- **New: the operation engine.** `helm-ops` grows a job model and a queue. Copy, move, delete,
  rename and mkdir become cancellable, pausable jobs with per-job and aggregate progress, running
  on worker threads over `VfsProvider` — so the same code path serves archives and remote mounts
  in later phases without special-casing.
- **New: conflict policy.** Every job pre-scans, so the destination collisions it can know up
  front are known up front. A collision it could not predict parks the job in a decision state
  rather than guessing. **A job never silently overwrites** — overwrite, skip, rename and
  apply-to-all are the four resolutions, and there is no fifth path that writes anyway.
- **New: a persisted queue.** Jobs journal their progress at checkpoints and survive the process
  that started them. A kill mid-copy resumes or rolls back; it never leaves a half-written file
  presented as complete, and never leaves an orphan behind.
- **BREAKING (in-repo): `Workspace::events()` becomes `Workspace::subscribe()`.** The current
  method hands back a `Receiver` borrowed from the workspace and neither `Sync` nor cloneable, so
  a consumer can share the workspace or pump its events but not both — recorded as FINDING-2 in
  Phase 2B-i, worked around there with a 16 ms polling loop. A job queue emits far more traffic
  than directory invalidation does, and ADR-0004's serve loop needs the identical thing, so it is
  fixed here rather than worked around a second time.
- **The wire gains a job surface.** `Command` gains job control and conflict resolution; `Query`
  gains job inspection; `Event` gains a job variant that is invalidation-shaped like the two
  already there — a dropped progress event stays recoverable by re-querying. The API schema
  snapshot bumps to v3.
- **`file.*` commands are registered and bound.** `F5` copy, `F6` move, `Shift+F6` rename in
  place, `F7` new directory, `Shift+Delete` permanent delete. Spelled `Shift+Delete`, not the
  `Shift+Del` that `ARCHITECTURE.md` §7.1 writes informally — the chord grammar names that key
  `Delete` and would reject the short form at load time.
- **`F8` and `Delete` stay unbound, deliberately.** They mean *delete to trash* to every Total
  Commander user alive, trash does not exist yet, and binding the most reflexive key on the
  keyboard to an unrecoverable delete is the one mistake this phase cannot take back. The
  existing guard test changes from "unbound" to "unbound, and here is the reason".
- **`helm-cli` stops reaching past the API.** The five write subcommands are re-pointed at the
  engine, closing the layering exception `apps/helm-cli/src/lib.rs` documents, with no change to
  their surface. New job subcommands drive the queue headless, because P2 says every feature must
  be drivable without pixels and this one especially must be.
- **The fault matrix runs.** ENOSPC, EACCES, torn writes and mid-job kill, against both `FakeVfs`
  and a real disk, asserting the data-safety invariants rather than asserting that the code was
  called.

**Explicitly not in this change**, and each for a stated reason:

- **Trash** (freedesktop spec / Recycle Bin / macOS) — a three-OS platform matrix orthogonal to
  whether the engine is correct. Its absence is why `F8`/`Delete` stay unbound.
- **Provider-negotiated fast paths** — same-device rename, reflink/CoW, `copy_file_range` — and
  the ≥ 95%-of-`cp` throughput budget that measures them. These are optimizations under an
  interface this change defines; defining it first is the point.
- **The queue UI** — progress strip and job panel — which is Phase 3B. Consequently the desktop
  shell still refuses to dispatch a write, and its guard test is re-anchored to 3B rather than
  deleted: a shell that can start a job it cannot show progress for, and that parks on a conflict
  it cannot display, is worse than one that does not start it.

## Capabilities

### New Capabilities
- `operation-engine`: the job model and queue — lifecycle (queued, running, paused, awaiting
  decision, complete, failed, cancelled), per-job and aggregate progress, cancellation that
  leaves no orphan, and the rule that every operation goes through `VfsProvider`.
- `conflict-policy`: pre-scan, the four resolutions, apply-to-all, and the transport-neutral
  decision protocol that replaces a callback with a parked job plus a command.
- `queue-persistence`: the journal — what a checkpoint is, what is written at one, and the
  resume-or-roll-back guarantee a restart must honour.

### Modified Capabilities
- `command-registry`: the "Phase-2A command coverage" requirement asserts that no `file.*`
  command exists. It becomes the inverse — a named set that must exist, with the argument-schema
  and enumeration obligations that every other command already carries.
- `keymap`: the Total Commander default map gains the write bindings, and gains an explicit
  requirement that `F8`/`Delete` remain unbound while trash is unimplemented, so the omission is
  a stated contract rather than an oversight a later change silently "fixes".
- `frontend-api`: the Command/Query/Event contract gains the job surface; the transport-neutrality
  requirement gains conflict resolution as its hardest case; the snapshot guard bumps to v3.
- `workspace-session`: the event bus requirement changes from a borrowed single-subscriber
  receiver to a movable subscription, and the workspace gains the engine handle.
- `helm-cli-ls`: "CLI drives every write operation headless" is re-pointed at the engine, and
  gains queue-driving subcommands.
- `file-panel`: "write operations SHALL NOT be reachable from this shell" is re-anchored — the
  blocker is now the missing queue UI (Phase 3B), not the missing engine.
- `crash-simulation`: extends from abandon-and-inspect at the provider to killing the *engine* at
  a journal checkpoint, which is what `ARCHITECTURE.md` §8.1 actually promises and what 3A-i
  recorded as out of its reach.
- `vfs-write`: a `SIGKILL` leaves a staging file on disk that `LocalProvider` hides from its own
  `list` (ADR-0014), so nothing can currently see an orphan in order to remove it. `WriteOptions`
  gains a caller-supplied staging tag and the provider gains an obligation to discard an
  incomplete write named by that tag — the hook ADR-0014 anticipated when it recorded that the
  Phase-3A-ii queue "is the component that will know a write was ever in flight".

## Impact

**Crates.** `helm-ops` goes from skeleton to the change's centre of gravity, gaining dependencies
on `helm-vfs` and `helm-api`. `helm-core` gains a dependency on `helm-ops` and owns the engine
handle; the graph stays acyclic (`helm-ops → {helm-vfs, helm-api}`, `helm-core → helm-ops`), and
`helm-api` keeps its zero in-repo dependencies. `helm-testkit` gains engine-level crash
simulation. `helm-platform` is untouched — trash is out of scope.

**Consumers.** `helm-cli` loses its layering exception and gains queue subcommands.
`helm-desktop` must migrate off `Workspace::events()` onto the new subscription, which deletes
its polling workaround and the FINDING-2 note that justifies it.

**Guards that will fail until they are updated, by design.** `helm-core`'s
`no_file_operation_command_is_registered`, `helm-desktop`'s `no_write_path.rs`, the keymap and
registry snapshots, and the `helm-api` schema snapshot. Each is a place where this change's
premise is currently asserted as fact; each must be changed deliberately rather than deleted.

**CI.** New gates: the fault matrix, the crash/restart suite, and a `helm-ops` coverage floor at
the 90% that `helm-core`/`helm-vfs` already carry. The engine is the crate where a coverage gap
means an unproven data-safety claim.

## Decision record

This change is recorded as ADR-0020 (`docs/adr/0020-engine-is-workspace-blind-one-event-bus.md`),
ADR-0021 (`docs/adr/0021-checkpoint-is-the-item-boundary.md`), and ADR-0022
(`docs/adr/0022-conflict-parks-as-data.md`).
