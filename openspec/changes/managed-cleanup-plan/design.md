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
