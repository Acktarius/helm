## Decisions

The planner is a pure function of configuration, leases, folder metadata, probe results and the clock. Only folders with a valid lease, of a kind whose action allows quarantine, past their retention, can get `quarantine`. `cache` folders never qualify by age; they are reported with size and the profile that owns them. Folders without a lease, or with an invalid one, are `report-only`.

Checks, all of which must pass for `quarantine`:

1. Direct child of an active root on the expected volume (volume identity from `folder-identity`), reached without links; no symlink, junction, mount point or other link reparse point anywhere in the folder.
2. Not pinned by the user, a `.keep` file or the lease.
3. Valid lease whose recorded path matches its location.
4. No live process recorded in the lease (process id plus start time, to survive id reuse), and no process whose working directory or executable is inside the folder.
5. No open files. On Windows this is proven at apply time by the rename; on Linux and macOS the planner uses process probes and an mtime grace period and marks the check `best_effort` in the plan.
6. Any Git working tree inside or registered in the folder is clean, has no unmerged or unpushed commits and no unreachable detached HEAD. Helm never removes worktrees.
7. Not matched by a user `never_touch` pattern.

A check that cannot run (probe unsupported, permission denied) blocks the folder and is reported with its reason. The scan is bounded under the P1 budgets and runs off the listing path.

A plan file records folder identities, not just paths, plus the config revision and an expiry, so `apply` can refuse a stale or altered plan.

## Implementation decisions

- **Process probe.** A `ProcessProbe` trait in `helm-platform` returns a snapshot of processes (id, start time, optional executable path, optional working directory) and a count of processes it could not inspect. Linux reads `/proc`; macOS uses `proc_pidpath` and `PROC_PIDVNODEPATHINFO`; Windows uses `QueryFullProcessImageNameW` and reads the working directory from the process environment block, including 32-bit processes on 64-bit Windows. No new crate without an overseer decision, a `tech-stack.md` row and an ADR. Processes that cannot be inspected do not block every folder: the in-use check is `best_effort` and the plan states how many were skipped. Fakes live in `helm-testkit`.
- **Lease process.** A lease `pid` that is alive with a start time equal to `pidStarted` (to the second) keeps the folder, even after `ended`.
- **Open files.** Windows marks the check `at_apply`, because the rename at apply time proves it. Linux and macOS mark it `best_effort`, use the process probe, and keep a folder whose newest modification is less than 15 minutes old.
- **One bounded walk per candidate.** Only expired, leased folders of eligible kinds are walked. The walk reports links without following them and checks for other reparse points, mount points, and entries on another volume. It sums bytes, finds Git worktrees and bare repositories, and records the newest modification time. Exceeding 200,000 entries or 1 TiB keeps the folder with a "too large to check fully" reason.
- **Git** runs the installed Git through `helm-vcs`. Any of these conditions blocks a folder.
  - A working tree is dirty, including untracked files.
  - A working tree has conflicts.
  - Any local ref or HEAD reaches commits that no remote-tracking ref reaches.
  - A detached HEAD is unreachable from any branch, tag or remote ref.
  - A repository registers linked worktrees outside the folder.
  - A Git repository is inside the candidate and its working tree is absent or outside it. This includes bare repositories and a candidate directory named `.git`.

  A `.git` entry with Git not installed means the check could not run. Helm never runs `git worktree remove` or `prune`.
- **never_touch.** `[policy] never_touch = [...]` in `managed.toml` and `managed.local.toml`. The two lists are combined. A pattern matches the folder name: `*` and `?` work as wildcards, matching is case-insensitive, and a pattern without wildcards must match the whole name. Set through `managed config add-never-touch PATTERN [--local]` and `remove-never-touch`, with `--dry-run` and `--json`, a description record and a row in the agent settings guide.
- **Plan file.** JSON with these fields:
  - `schema: "helm.plan/v1"`, `created`, `expires` (one hour later), `platform`;
  - `configRevision`: BLAKE3 of both configuration files' bytes, with a missing file counted as empty;
  - one entry per folder: path, identity (volume and file id), root, kind, verdict, plain reasons, bytes (or null with a reason) and a map of checks to `passed`, `failed`, `best_effort`, `at_apply` or `could_not_run`.

  Written atomically. A JSON Schema lives in `docs/schemas/helm-plan-v1.schema.json`. Planning writes nothing else.
- **Verdict order.** A folder without a valid, path-bound lease is `report-only`. A pinned folder, a `cache` folder, a folder of a kind that does not allow quarantine, and a folder that has not expired are each `keep`. Otherwise any `failed` or `could_not_run` check means `keep` with reasons; if not, the verdict is `quarantine`.
- **CLI.** `helm-cli managed plan [--out FILE] [--json] [--root ID]` prints verdict counts and expected bytes, then each folder with its verdict and reasons.
