## Context

See [the proposal](proposal.md) for the user problem. Current scans in `managed/intake.rs` infer redirection from enabled profiles and stop sizing a candidate at 25,000 entries. The default report in `managed/report.rs` sees the Cargo cache container as one item. The daily task in `managed/scheduled.rs` needs a recorded end time to set a folder aside and a quarantine period to purge it. Shell startup can allocate a session without any corresponding close.

During investigation, none of 653 session records had an end time. The running desktop and a CLI used by shell hooks lived inside the checkout's build output. These are regression fixtures, not product defaults.

## Goals / Non-Goals

- A developer can enable protection without choosing a destination, installing shell integrations, or understanding retention settings. It works with profile-free terminals, long-lived agents and a closed UI.
- Preserve explicit routing, leased folders, recovery and existing CLI contracts. Keep policy in Rust and paginate reports in both frontends.
- A reserve is a goal. Helm cannot intercept arbitrary writes, guarantee build estimates or reclaim space that contains only protected data. No system service, global filesystem interception, silent project edits or automatic worktree removal.

## Decisions

### 1. Separate protection from routing

Use one versioned machine-local protection document beside `managed.local.toml`, with a matching example. Store enrolled volume identities and paths, requested free bytes, allowed disposable categories, automation consent and a revision. Scanning a projects folder grants read access for discovery only. A volume root may be a space target but never a recursive deletion scope. Validate identity, scope, units, exclusions and consent together. Use core setting descriptions and transactional edits.

Leave `managed.toml`, `managed.local.toml` and existing environment variables alone. A new user needs no allocate root. Keep `managed env`, `managed exec`, injection for explicitly configured Helm terminals and the wiring controls in Advanced. Shell and agent hooks only help users who want per-session paths. Changing TEMP for every program creates a sign-in dependency and provides no reliable ownership evidence.

An alternative was to redirect new Cargo intermediates using `CARGO_BUILD_BUILD_DIR`. A metadata probe confirmed workspace-specific expansion on Cargo 1.95. This still changes where tools write and misses existing output. Exclude such redirection from the protection flow.

### 2. Measure in place and classify conservatively

Share discovery with intake. Enumerate approved local paths without following links, deduplicate overlapping discoveries by volume and object identity and split per-worktree outputs. Record measured logical bytes, confidence, last observed writes and reasons independently. Keep resumable, bounded scan progress outside the project. Restart a changed subtree on identity or revision mismatch. Unknown sizes remain pending. A warm healthy check reads free capacity and recent samples without traversing large trees.

Use built-in recognizers in core. Profiles and repository files cannot supply executable cleanup commands or relax safety rules.

| Data | Eligible action |
| --- | --- |
| Completed disposable session output | Remove only verified idle contents after applicable keep periods. Preserve open, pinned and uncertain sessions. |
| Cargo | Match the workspace and actual output layout with independent tool metadata. Restrict removal to verified regenerable intermediate units, such as inactive incremental compilation data. Protect final executables, installed tools, custom outputs and mixed trees. |
| sccache and package caches | Recognize their configured locations. Use supported, scoped native limits or maintenance only with explicit permission for that tool and location. Otherwise explain the manual action. |
| Test and temporary files | Require a recognized producer, evidence of completion and a disposable layout. Shared user temp and pinned descendants stay protected. |
| Dependencies, worktrees, Docker and WSL | Show costs and review options. No automatic removal of dependencies, VM images, volumes or worktrees. |

Prefer verified completion from supervised commands. For old unclosed sessions examine owner identity including process start, child supervision, open handles and changes since the last observation. An exited launcher or elapsed time alone proves nothing. Leave ambiguous sessions open with a specific review action. Do not execute repository code during discovery.

### 3. Coordinate checks per physical volume

Reuse user-level scheduler backends from ADR-0180 with a distinct protection task. A five-minute trigger and checks at startup, job admission and job completion complement short checks during active supervised jobs. Keep the legacy daily check independent. A scheduler implementation that cannot provide the requested cadence reports degraded coverage. Verify task identity, command path and successful runs. Never claim active protection on installation failure.

Serialize decisions across processes using a short per-volume lock and persistent reservations tied to a supervised job. For a participating job, calculate

`available = free bytes - reserve - outstanding reserved growth`

Count each reservation once, conservatively retaining the full estimate until release unless attributable growth is known. For multiple volumes acquire locks in stable identity order and admit all or none. Record the reservation before starting the process. Release on failure, cancellation or confirmed completion. A suspected orphan with uncertain ownership remains visible and blocks reuse until resolved. Never hold a lock while waiting for a build or walking files.

A recent drop that projects a reserve breach before the next check starts early cleanup. Under pressure first remove eligible expired disposable items, then least recently used verified intermediates, then authorized cache excess. Respect minimum keep times at every level. Recheck free space after each batch, aiming for the reserve plus requested growth and a small recovery margin. Stop on success or exhaustion. If admission still fails, report the shortfall and hold the job for retry or cancellation. Unmanaged jobs keep running. A daily-only report misses short bursts, while an always-on daemon would change Helm's operating model.

### 4. Make permanent cleanup a separate operation

Keep the existing lease plan, quarantine and restore protocols from ADRs 0164 and 0170. A new, explicitly authorized operation is the only direct-delete path. Never convert an old plan, an enabled tool profile, cache age or a scanned folder name into that permission.

Bind each plan to the policy revision, volume, path, identity, producer evidence and expiry. Revalidate before each destructive batch, including project rules, active jobs, tool references, pins, Git state, recent writes, locks and no-follow confinement. Refuse on incomplete proof. Use platform-specific identity-bound operations. Where safe coordination with concurrent writers cannot be established, leave the unit for review. A successful rename is insufficient proof of inactivity.

Delete eligible items in their original locations, without a move, junction or trash step. Use bounded low-priority workers in the shared operations infrastructure. Journal progress outside the target, checkpoint at batch boundaries, and recover only after fresh authorization and identity checks. Cancellation stops further work. Deleted bytes cannot be restored. Keep settings locks out of traversal and deletion. Reuse verified inventory for prioritization while retaining last-moment checks.

Report estimated logical size, verified removals and the observed change in free bytes separately. Hard links, open handles and other writers can make those numbers differ. Only the latest physical free-space reading determines whether the goal is met.

### 5. Give every frontend one contract

Extend `helm-api` with typed protection settings, health, paged inventory, action previews, progress and reservation results. Use `helm-cli managed protect` with `status`, `configure`, `scan`, `clean`, `check`, `repair`, `run` and `disable`. Configuration and destructive commands offer dry runs and explicit consent. The internal scheduled invocation may exercise only the saved authorization. The run command wraps an argument vector with requested growth and volume, inheriting normal paths without allocating a session. Reuse the supervisor behind `managed exec` while preserving its existing contract.

Desktop and TUI render the same live state and commands. The first screen shows drive goals, watched paths, permission and effective coverage. Keep the existing locations, tool configuration, quarantine and explicit Scan & Move tools under Advanced. Separate repair of protection from repair of optional wiring.

## Risks / Trade-offs

- **Incorrect ownership** → Fail closed when evidence is weak. Show why a path is excluded and what could make it eligible.
- **Insufficient safe space** → Show the remaining shortfall, protected consumers and available review actions. Never escalate permissions or terminate another process.
- **Cleanup hurts subsequent builds** → Prefer cold, cheap-to-regenerate data and stop after recovering headroom. Measure rebuild cost and responsiveness on Windows before tuning concurrency.
- **Crash or concurrent edits** → Recheck consent at each batch and invalidate stale plans. Keep the journal until partial outcomes are visible.
- **Platform differences** → Surface unsupported checks, scheduling or tool maintenance as gaps. Preserve useful read-only reporting.

## Migration Plan

1. Ship read-only coverage and health checks first. Detect missing schedules, incomplete legacy policies, unresolved sessions and existing redirects without repairing them on upgrade.
2. Offer a single reviewed enable action. Stage the settings, verify the task and run a non-destructive health check before activating deletion permission. A failure leaves automation inactive with a repair action. Preserve unrelated tasks and prior settings.
3. Offer a separate preview to retire Helm-owned routing. Restore recorded previous values only where ownership still matches. Leave conflicts, files and running processes alone. Identify programs that need a restart.
4. Disabling protection revokes new work and stops pending batches, removes only its task and retains the audit history. Preserve legacy configuration and active job accounting. Roll back by disabling before downgrading. Permanently deleted output needs rebuilding.
