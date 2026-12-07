# 0183. Supervise `managed exec` runs and confine protection-only `.helm/managed.toml` rules

- **Status**: Accepted
- **Date**: 2026-12-07
- **Area**: Managed folders (`helm-platform`, `helm-core`, `helm-cli`)
- **Related**: [2026-12-07-managed-exec-and-project-rules](../../openspec/changes/archive/2026-12-07-managed-exec-and-project-rules/), [ADR-0164](0164-managed-folders-use-an-open-location-bound-lease.md), [ADR-0165](0165-tool-profiles-are-data-only-environment-maps.md), [ADR-0168](0168-cleanup-plans-fail-closed-and-probe-git-as-untrusted.md), [ADR-0182](0182-unify-managed-roots-shell-hooks-and-undoable-intake.md)

## Context

Two operational gaps remained in Helm's managed-folders model:

1. Commands and test runs killed mid-flight could leave orphaned child processes holding files open inside a session folder, while an open session could not prove its children had exited.
2. Repositories know which project subfolders are build output, evidence, or golden fixtures that must never be touched, yet a cloned untrusted repository must never be able to enroll roots, shorten retention, authorize cleanup actions, inject environment variables, or invoke programs.

## Decision

1. **Direct-argv OS supervision for `helm-cli managed exec`.** `helm-cli managed exec [--kind] [--repo] [--producer] [--why] -- <argv>` allocates a managed session folder and environment, spawns `<argv>` directly without invoking a shell, forwards termination signals, stops only leftover children inside that run's supervision boundary when the primary command exits, records `ended` and `exitCode` in `.helm-lease.json`, and exits with the command's exit code.
   - **Windows**: runs the child suspended, assigns it to a private Job Object (`KILL_ON_JOB_CLOSE`) associated with an I/O Completion Port (`JOB_OBJECT_MSG_NEW_PROCESS`), resumes the initial thread, forwards console control events, terminates only that job on exit, and scans transitive descendants of all recorded job PIDs via Toolhelp32 to catch breakaway children and grandchildren without blaming unrelated bystanders.
   - **POSIX (Linux / macOS)**: places the child in a dedicated process group (`setpgid(0, 0)`), hands off controlling-terminal foreground ownership inside `pre_exec` (restoring Helm's group on drop so interactive children do not stop with `SIGTTIN`), forwards `SIGINT`/`SIGTERM`/`SIGHUP` (plus `PR_SET_PDEATHSIG(SIGTERM)` on Linux), waits for leader exit with `waitid(P_PID, ..., WEXITED | WNOWAIT)` so the unreaped zombie keeps `pgid` reserved while stopping remaining group members, and detects escaped daemons via a race-free `FD_CLOEXEC` sentinel pipe plus Linux `/proc/<pid>/environ` or macOS `KERN_PROCARGS2` checks for `HELM_SESSION_DIR`.
   - **Fail-closed breakaway handling**: if any child escapes supervision or verification fails, Helm keeps `ended` unset, records `supervisionLost` on `.helm-lease.json`, warns on stderr, reports the supervision loss, and fails `CheckName::InUse` in cleanup plans and apply re-checks so the session stays protected until explicitly closed.

2. **Confined, protection-only `.helm/managed.toml` project rules.** Reusing `project-places` discovery and confinement (nearest `.helm/managed.toml` walking upward up to 32 ancestors, 64 KiB cap, expanded TOML nesting guard, repo-relative literal paths with no `..`, no absolute/drive paths, and no links on `.helm`, `.helm/managed.toml`, or declared targets):
   - Allowed capabilities are strictly additive protection: labeling folders with a known `kind`, recommending `profiles`, lengthening retention (clamped to user `policy.max_retain_days`), and adding `never_touch` paths.
   - Disallowed or unknown keys (`root`, `env`, `command`, `action`, `auto_quarantine`, `auto_purge`, etc.), out-of-project paths, links, oversized files, or any retention shorter than the user's effective retention (including finite retention over a no-expiry kind like `cache`, root `retain_days` overrides, or on-disk lease kinds for `[[folder]].retain_days`) reject the **entire file** with sanitized diagnostics so user policy applies unchanged across all folders in the root.
   - Rules apply only to folders inside configured managed roots, are re-checked across `report`, `plan`, `view`, and `quarantine` apply, and every contributed rule names its `.helm/managed.toml` source file.

## Alternatives considered

- **Running `managed exec` through a shell (`sh -c` / `cmd /C`)** — rejected because it introduces shell-quoting and injection hazards and adds an extra wrapper process between Helm and the command's exit code.
- **Reaping the POSIX leader before calling `killpg`** — rejected because once the leader is reaped, the OS can recycle the PGID and cleanup could signal an unrelated process group.
- **Partial acceptance of `.helm/managed.toml` (ignoring bad keys while applying valid ones)** — rejected because partial application obscures hostile or broken rules and can create scan-order-dependent behavior; whole-file rejection is predictable and fail-closed.
- **Allowing projects to shorten retention or enroll roots** — rejected because a cloned untrusted repository could accelerate deletion or bring arbitrary directories under cleanup.

## Consequences

### Positive
- Agents, test runners, and scripts can wrap one-shot commands with `helm-cli managed exec` and get guaranteed cleanup of leftover children, exact exit codes, and automatic session closure without touching unrelated processes.
- Repositories can protect golden fixtures and extend retention for project artifacts while remaining strictly unable to weaken user safety policy.
- Shared core loading ensures `managed report`, `managed plan`, `managed apply`, desktop, and TUI all observe identical project rules and supervision-loss blocks (P2).

### Negative
- On Windows, an elevated or access-denied breakaway descendant whose start time cannot be queried is skipped to avoid false positives on recycled PIDs; same-user children remain fully covered.
- On POSIX, an escaped daemon that calls `setsid()`, closes all inherited FDs, AND strips `HELM_SESSION_DIR` from its environment is no longer distinguishable from unrelated processes after the leader exits.

## References

- `crates/helm-platform/src/managed_exec.rs`
- `crates/helm-core/src/managed/exec.rs`
- `crates/helm-core/src/managed/project_rules.rs`
- `apps/helm-cli/tests/managed_exec_and_project_rules.rs`
- `docs/managed-session-setup.md`
