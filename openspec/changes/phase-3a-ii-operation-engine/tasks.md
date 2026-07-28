## 1. The VFS hook a killed process needs

- [x] 1.1 Add `WriteOptions::staging_tag`, documenting that a provider which stages incorporates it and one which does not ignores it — `WriteOptions` has been an empty struct since Phase 1, so this is the first thing it ever carries and sets the precedent for what belongs there. Carried as a validated `StagingTag` newtype rather than a bare `String`: the value reaches a real filename, and sanitizing instead of refusing would map two tags onto one artefact name so that discarding either took both
- [x] 1.2 Add `VfsProvider::discard_incomplete(&self, dest: &VPath, tag: &StagingTag) -> Result<()>` with a no-op default; state on the trait that it must be safe to call when nothing is there and must not touch an artefact under a different tag. Tag is **required**, not `Option`: an absent tag could only mean "discard anything staged here", which is precisely the clobbering the obligation forbids
- [x] 1.3 Implement both in `LocalProvider`: fold the tag into the staging name beside the existing pid-and-counter, and make `discard_incomplete` find and remove exactly that artefact
- [x] 1.4 Implement both in `FakeVfs`, so the engine's fast tests exercise the same contract the real provider honours
- [x] 1.5 Extend the conformance suite to cover tagged writes and discard. **No `Expectations` field was needed** — every property observable through the trait holds for staging and non-staging providers alike, so a descriptor would have described nothing
- [x] 1.6 Prove the guards discriminate. **The planned mutation exposed the wrong instrument instead** (FINDING-1): a no-op `discard_incomplete` in `LocalProvider` leaves the whole conformance suite green, because the artefact it fails to remove is invisible through the trait by obligation. The tests that do catch it read the medium directly — `local_write_atomicity.rs` via `std::fs`, and the fake's crash tests via staging-slot inspection. Seven mutations run in total; the six against naming, matching and tag validation are each caught by a named test
- [x] 1.7 Test the collision cases the naming scheme creates, since both are one small constant away from deleting a live write: a tag that looks like a process id must not reach an untagged artefact, and a tag must not match an artefact whose tag it is merely a prefix of

## 2. The job model, before anything executes

- [x] 2.1 Take `helm-ops` off its Phase-0 skeleton: dependencies on `helm-vfs` and `helm-api`, module layout, and the crate-level doc that says what an engine is and is not
- [x] 2.2 Define `JobId` (in `helm-api`, minted by the engine — the shape `TabId` already has, so the wire types carrying it need no conversion), `JobRequest`, `JobState` and the item model, with the two clean-vs-errors terminal states distinguishable without reading the error list
- [x] 2.3 Define `ConflictPolicy` and `ErrorPolicy` as caller-supplied. `ConflictPolicy` deliberately has **no `Default`** — a default is how "never silently overwrite" erodes; `ErrorPolicy` does, and the asymmetry is pinned by a test so removing it has to argue
- [x] 2.4 Build the pre-scan: walk sources through `VfsProvider`, produce an ordered plan with destinations and byte totals, directories before their contents. A move is planned **shallowly** (one item per top-level source) because it may well be a rename, and walking a tree to discover it is moving three bytes sideways costs more than the move
- [x] 2.5 Identify scan-time collisions in the plan, carrying *what* is in the way rather than only that something is — replacing a file and replacing a directory are not the same decision
- [x] 2.6 Assert the engine's independence structurally. Two guards, not one: the manifest's dependency set is pinned exactly (the engine cannot name a workspace type it has no dependency on), and the source is scanned for `std::fs`, which needs no dependency at all. The scan **walks `src/`** rather than naming files — a guard that names files stops covering the file added after it was written, which is exactly the bug the last phase shipped
- [x] 2.7 Never walk *through* a symlink. Recursion happens only into `FileType::Dir`, and the delete case is why: following a directory link would plan the removal of files living somewhere else entirely. Tested against a real disk, since `FakeVfs` cannot build a symlink
- [x] 2.8 Mutation-verify the group: 12 mutations, each caught by a named test. One survived first time — removing the sort of directory children — because `FakeVfs` happens to list in order, so the determinism test could not see it; fixed with a provider that deliberately lists backwards

## 3. Executing an item

- [x] 3.1 Copy one file through `read`/`write` handles, honouring the accepted-byte count that 3A-i's short-write fault exists to catch
- [x] 3.2 Recursive copy: create each destination directory before writing into it; test a several-level tree matches the source in structure and content. A destination directory of the same name is **merged into**, not refused — no data is lost by a directory that already exists, and every file inside still meets the policy on its own
- [x] 3.3 Delete, post-order, both `DeleteMode`s; test no step attempts to remove a directory that still holds entries
- [x] 3.4 `mkdir` and in-place `rename` as single-item jobs. `CreateDir` and `EnsureDir` are separate actions: an explicit new-directory job refuses a name already taken, a copy walk tolerates one, and the two make different promises rather than sharing a flag
- [x] 3.5 Move: attempt `rename`, fall back to copy-then-delete on `VfsError::CrossDevice` (added to the VFS error surface — it is the one rename failure that is not a failure, and folded into `Io` it would be indistinguishable from a permission denial). Directory-onto-directory merges, because `rename` never replaces a directory
- [x] 3.6 Test the fallback's safe direction directly — **and it was not safe**. Under the default continue-past-errors policy the removal half ran even when its copy had not, deleting the source of a file that failed to copy. `PlanItem::guarded()` now makes the removals conditional on a clean copy phase, skips included: a skip means the destination kept content of its own, so removing the source would lose the user's version
- [x] 3.7 Verify the write-time collision check is genuinely separate from the scan: create a destination between scan and execution and confirm it is caught, since a design that trusted the scan would be a TOCTOU hole
- [x] 3.8 Mutation-verify: 10 mutations. One survived on a **non-discriminating fixture** — the skip guard could not be reached because a move onto an existing directory was being skipped wholesale at its top-level name. Fixing the fixture exposed the merge semantics above, which was a real gap

## 4. Control and progress

- [x] 4.1 Worker threading: one thread per running job, a configurable maximum defaulting to 1, and a control word checked at chunk and item boundaries. The switch is an atomic rather than a channel because it is read while the worker holds a write handle open, where anything that could block would be a deadlock waiting on a slow disk
- [x] 4.2 Pause and resume; test a job paused partway resumes without rewriting what it already did
- [x] 4.3 Cancel; test that cancelling mid-item leaves no destination entry and no staging artefact, and that completed items survive. Cancel is an unconditional store, not a compare-and-swap from *running*: a cancel arriving while the worker has not yet noticed an earlier pause must still land, or the job comes to rest as merely paused after the user gave up on it
- [x] 4.4 Progress: items done against total, bytes done against total, aggregate across running jobs — terminal jobs excluded, or the aggregate climbs forever and means nothing
- [x] 4.5 Emit on item completion and byte thresholds only — no timer, no clock — and test that the same job over the same fixture produces the identical emission sequence twice
- [x] 4.6 Per-item failure recording with `ErrorPolicy::Continue` as default; test one refused item leaves the other nine attempted and the job `CompletedWithErrors`. A job that only *skipped* also ends `CompletedWithErrors`: it did less than it was asked to, and a caller that cannot tell will report a full copy that copied nine files out of ten
- [x] 4.7 Bounded error window (offset and length) with a separately reported total, per ADR-0002. Scan errors are folded into the same list, since a source that could not be read is work the job will not do
- [x] 4.8 Replace every timing-dependent hold in the tests with a **gate**. `FaultRule::delay` advances a `TestClock` and never touches wall time — correct for the harness, useless for holding a concurrent job still — so four tests were passing or failing by luck. A gating provider wrapper blocks the worker at a counted operation until the test releases it, which makes "paused after N items" a fact rather than a hope
- [x] 4.9 Mutation-verify: 15 mutations. Three survived first time and each exposed a real gap — pause-then-cancel was uncovered, a skip-only job was uncovered, and the engine's own copy of the cross-device guard was covered only through the runner's. One mutation also turned a failing assertion into an unbounded hang, which is how `Engine::wait` learned to return on `Paused` as well as on `AwaitingDecision`: neither settles without the caller doing something

## 5. Conflict policy

- [x] 5.1 Implement all five policies; test each against an existing destination and assert what the destination holds afterwards, not what the engine reported
- [x] 5.2 Park on `Ask`: transition to awaiting-decision, record the conflict, and stay there
- [x] 5.3 Resolve by plain data — `ConflictDecision` plus a job id — with no closure, channel or process-local reference anywhere in the path. `ConflictDecision` is deliberately **not** `ConflictPolicy`: `Ask` is not an answer, and a type that could carry it would let a frontend resolve a parked job by parking it again
- [x] 5.4 Apply-to-all binds the remainder of that job only; test a second concurrent job with `Ask` still parks. Both jobs are submitted **before** the decision, because a leak cannot reach a record that does not exist yet
- [x] 5.5 Deterministic rename resolution with a documented rule; test the same collision twice yields the documented first and second alternatives, and the pre-existing entry is untouched
- [x] 5.6 The absolute, exhaustively: every operation kind against every policy over an occupied destination, failing if any combination writes without authorisation. **It found two real gaps.** `mkdir` onto an existing *file* refused even under `Overwrite`, because the refusal had been written for directories and applied to everything — so `Overwrite` meant two different things depending on which action reached the destination. And the sweep needed a third answer beyond "these bytes" — a copied tree legitimately replaces a file with a *directory* under `Overwrite`, which no byte comparison can express
- [x] 5.7 Declare the one authorised exception rather than omitting it: a directory destination is never discarded, not even under `Overwrite`, matching `VfsProvider::rename`. Tested against an **empty** directory, because a populated one is protected by the provider's own refusal and the test would pass against an engine that tried and failed
- [x] 5.8 Mutation-verify: 12 mutations, each caught by a named test. Two survived on non-discriminating fixtures — one where the second job was submitted after the decision it was meant to be immune to, one where the provider's own refusal masked the mutation

## 6. The journal

- [x] 6.1 Append-only JSON Lines with a version record; the engine takes an opened `Journal` rather than a path — `journal.rs` is the only module licensed to touch a real filesystem, and a constructor elsewhere taking `AsRef<Path>` would spread that licence. The independence guard is what noticed
- [x] 6.2 Journal the destination and staging tag, and fsync, **before** creating the write handle — the ordering is the whole point, since a tag recorded afterwards leaves a window a crash lands in
- [x] 6.3 Checkpoint on item completion; record conflict resolutions, plan expansions and the terminal outcome. The terminal record is made durable *before* the state becomes observable, so "the journal says what happened" has no race in it
- [x] 6.4 Reopen a journal into a live queue: jobs, states, plans, recorded failures, and a parked job still parked and still resolvable — the property a callback could never have, since it would have died with the process that registered it
- [x] 6.5 Torn-tail recovery: truncate a journal mid-record and confirm every complete record before it survives, the partial one is dropped, and no error is raised. A file that is not a journal, or is a format this build does not know, is refused rather than guessed at
- [x] 6.6 Recovery calls `discard_incomplete` for every destination recorded in flight; test that a second writer's unrelated in-flight artefact in the same directory is untouched
- [x] 6.7 A journal write failure stops the job it describes rather than continuing un-journaled
- [x] 6.8 Refuse to resume a job whose paths could not be recorded faithfully. `VfsName` carries exact OS bytes and its display is a lossy projection (ADR-0006), so a non-UTF-8 name cannot round-trip through the journal — and resuming against a *nearly* right path would act on a different file. Recorded as `exact: false`, failed on reopen, tested with a real non-UTF-8 name
- [x] 6.9 Mutation-verify: 12 mutations. Three survived first time, two of them because no test resumed a genuinely **non-terminal** job — every existing test reopened something already finished, which needs no cursor at all. Fixed by truncating a journal mid-job, which is also the only way one process can model a crash
- [x] 6.10 State the limit: **that the fsync happens cannot be tested from inside the process.** Killing a process does not lose page-cache contents, so even group 7's real kill would pass without it; only cutting power to the device would show it. Asserted instead: a record is readable through a separate handle by the time the call returns

## 7. The falsification pass

The change's load-bearing group. Everything before it asserts the engine works;
this one tries to make it fail.

- [x] 7.1 Fault matrix over the engine: ENOSPC and EACCES at the open, mid-chunk-stream, on a read; torn writes capped at 1, 7, 1024 and 8191 bytes; first item, middle item, last item; and across a sequence — "the second write of the fourth file", the composition primitive ADR-0016 built for exactly this
- [x] 7.2 Assert invariants, never call counts: after every fault, every destination is the complete source or is absent, and no artefact remains. Plus the other half, which a one-sided soundness check leaves open — a job that reports a *clean* completion must have produced the whole tree, or an engine could report success having published nothing
- [x] 7.3 Engine kill-at-checkpoint, for real. The engine runs in a **child process** and the parent sends `SIGKILL` at each checkpoint in turn, choosing the moment by watching the journal rather than by sleeping. Invariants asserted after every kill, after recovery, and after the resume finishes the work
- [x] 7.4 Prove the kill does not unwind — the artefact is asserted **present before recovery runs**. A crash simulated by panicking would run `WriteHandle::Drop`, clean up, and pass while proving nothing; the test says so in its own failure message
- [x] 7.5 Run against `LocalProvider` as well as `FakeVfs`, and make the real disk genuinely refuse: an unreadable source, an unwritable destination, and a destination sealed *after* some items have landed. The first draft ran ten clean runs wearing the matrix's names, which is the non-discriminating-fixture trap again
- [x] 7.6 Mutation-verify: 8 mutations against the data-safety invariants themselves. Three survived first time. Two were scope errors on my part — run against too narrow a suite — and the third was real: `copy_bytes` dropping the result of `finish` would report an item done that never published, and no fault in the matrix could produce it, because the scheduler has no `OpKind` for publication. Fixed with a provider that accepts every byte and then refuses to publish
- [x] 7.7 `cargo llvm-cov clean` first, then confirm `helm-ops` clears 90% — **94.5%**

## 8. The wire

- [x] 8.1 `helm-api`: `JobId`, `JobSubmission`, submission and control commands, the conflict-resolution command, job/job-errors queries, and the job event
- [x] 8.2 Job events carry identity and monotonic state only; asserted **structurally on the serialised form**, because the rule is about what crosses the boundary and a field added later would cross it whether or not anyone remembered
- [x] 8.3 Test the recovery property from both ends: nothing a job event omits is unreachable, and everything it omits is present in the query result
- [x] 8.4 Bump the schema snapshot to v3
- [x] 8.5 Regenerate the desktop frontend's types — **and the build broke, exactly as ADR-0018 promises it would.** A three-variant `Event` union no longer narrows the way a two-variant one did, so the frontend could not quietly go on believing in the old shape. A job event now returns no tab and reaches no listing subscriber, since answering it by re-querying a tab would be a guess
- [x] 8.6 Share `ConflictPolicy`, `ConflictDecision`, `ErrorPolicy` and `JobState` with `helm-ops` rather than mirroring them. They carry no engine internals — only the choices a caller makes and the states a caller reads — so parallel types would exist solely to be converted between. `SortKey` stays mirrored, and the difference is the point: `helm-core` would have to take a serde dependency to share its version, while `helm-ops` already has one for the journal
- [x] 8.7 Refuse the job surface explicitly in `helm-core` until group 9 wires an engine — `CoreError::NoEngine`, not a silent `Ok`. A caller that submitted a copy and got success back would have every reason to believe files were moving
- [x] 8.8 Pin the two defaults that could quietly change meaning: an omitted `apply_to_all` means *this one*, never *all of them*, and a submission with no conflict policy is refused rather than defaulted into one

## 9. Core: the wiring, and FINDING-2

- [x] 9.1 Replace `Workspace::events()` with `subscribe()` returning an owned, movable `EventSubscription`; the old method is gone in the same commit rather than deprecated
- [x] 9.2 Test the property that was missing: a subscription moved to another thread and blocked on there. **The old API would not have compiled that function**, which is exactly why the shell had to poll
- [x] 9.3 The bus fans out — several subscribers, each seeing every event — because ADR-0004's serve loop and a live frontend are two consumers of one stream. A **bounded backlog** catches a late subscriber up: a workspace begins enumerating the moment it is constructed, before any consumer can exist, so a stream with no replay makes "watch this directory" structurally unable to see the directory it was opened on. Not hypothetical — it broke `helm-cli watch` the first time this fanned out
- [x] 9.4 `TaggedEvent` becomes an enum. A job event has no pane and no tab, and a `TabId` invented for it would be a lie a consumer might act on; adding the variant turned every `match` in the tree into a compile error asking what it wanted to do about jobs
- [x] 9.5 Register `file.copy`, `file.move`, `file.rename`, `file.mkdir`, `file.delete_permanent`; each reads the selection (or the cursor entry) and the other pane's directory and submits a job. A dispatch with nothing chosen is refused rather than treated as "everything in this directory"
- [x] 9.6 Invert `no_file_operation_command_is_registered` into `every_file_operation_command_is_registered`
- [x] 9.7 Add the trash-absence guard: nothing may be discoverable that sounds recoverable, and any id containing "delete" must say "permanent" in both id and title — because `Query::Commands` enumerates the registry verbatim and a plausible `file.trash` would be offered by the palette
- [x] 9.8 Bind `F5`, `F6`, `Shift+F6`, `F7`, `Shift+Delete`; leave `F8` and `Delete` unbound with a test that fails if either becomes bound. Spelled `Shift+Delete`, since the chord grammar rejects `Shift+Del` and the binding would fail to load rather than fail loudly
- [x] 9.9 Update the keymap, registry and API snapshots deliberately
- [x] 9.10 Attach the engine to the workspace and bridge its events onto the same bus, so the wire carries one ordered stream
- [x] 9.11 Migrate `helm-desktop` off the polling pump — it blocks on a subscription now, and a test asserts no `sleep`, no interval and no `try_recv` remain in the production half of that file. `drain_events` is deleted, which its own doc comment said would happen when the API gap closed

## 10. The CLI, and the layering debt

- [x] 10.1 Re-point `mkdir`, `delete` and `rename` at the engine with **no change to their surface** — the exception was scoped so that discharging it is invisible to a user, and that is the test of the scoping
- [x] 10.2 **`write` and `read` stay on the provider, and the exception is narrowed rather than closed.** The engine's vocabulary is copy, move, delete, rename and mkdir; "take bytes from stdin and put them in a file" is none of those. They exist to exercise the *provider's* streaming write contract from a shell — which is what `--fail-after-bytes` is for — and inventing a `JobRequest::WriteBytes` to satisfy a comment would put a test affordance into the operation vocabulary permanently
- [x] 10.3 One-shot subcommands run through a queue that lives only for that command, so they meet the same conflict policy, journal and recovery as anything else
- [ ] 10.4 A source test pinning exactly which functions may reach a provider directly, so the narrowed exception cannot widen unnoticed
- [ ] 10.5 Queue subcommands: copy, move, list the queue, show a job, pause, resume, cancel, resolve a conflict
- [ ] 10.6 Foreground mode that waits for a terminal state and exits non-zero on anything but a clean completion — the `settle` helper exists and is used by the one-shot commands; what is missing is the subcommands that expose it
- [ ] 10.7 `--on-conflict` defaulting to fail
- [ ] 10.8 An explicit queue location surviving between invocations
- [ ] 10.9 Kill a foreground job mid-copy, run again against the same queue, and confirm it recovers
- [ ] 10.10 Extend `e2e.json` to drive the whole loop and record it with `forge e2e run`

## 11. The shell, the docs, and the gate

- [ ] 11.1 Migrate `helm-desktop` to `subscribe()`; delete the polling pump and the FINDING-2 comment that justified it
- [ ] 11.2 Test that no interval-driven drain remains, that a watched change still refreshes the panel, and that a command runs while the shell waits on an event
- [ ] 11.3 Re-anchor `no_write_path.rs` from "until Phase 3A-ii" to "until the queue UI in Phase 3B", and make the refusal structural at the bridge rather than a frontend choice
- [ ] 11.4 CI: `helm-ops` coverage gate at 90%, the fault matrix, and the crash/restart suite as their own steps, each named so a failure says which invariant broke
- [ ] 11.5 Update `docs/core-guide.md` (the layering rule now holds without an exception), `docs/running-helm.md` (the CLI drives operations; the shell still does not), `docs/architecture.md`, and `docs/MVP-PLAN.md`'s Phase 3 status
- [ ] 11.6 Full-workspace verification on all three OSes: `cargo test`, clippy, fmt, coverage gates, snapshots, `forge e2e run`, and the desktop acceptance run
- [ ] 11.7 Self-audit each group against its spec requirements; confirm every scenario in the three new capabilities has a test that would fail without the behaviour
