## 1. Planner

- [x] 1.1 Test verdicts on `FakeVfs` with the stepped clock: expiry, missing and invalid leases, cache kind, pins, `never_touch`; count evaluations.
- [x] 1.2 Implement the planner and plan file with identities, config revision and expiry.

## 2. Probes

- [x] 2.1 Process probe (id plus start time, working directory, executable) per OS behind a trait; fakes in `helm-testkit`.
- [x] 2.2 Link and volume checks without following links, including descendants.
- [x] 2.3 Git state through `helm-vcs`: dirty, unmerged, unpushed, unreachable detached HEAD.
- [x] 2.4 Unsupported or failing probes block with a reason; test each.

## 3. API and CLI

- [x] 3.1 Add the plan query; update snapshots; `helm-cli managed plan --out`.
  - The `managed_plan` CLI tests passed on Windows. The saved plan matched JSON
    output, both verdicts matched the fixture, and the root and config hashes
    matched before and after planning.

## 4. Product loop

- [x] 4.1 Through `helm-cli`, build a root with an expired session, a pinned folder, a folder holding a running child process, a folder containing a junction or symlink, a dirty Git worktree and a copied lease; assert only the expired session gets `quarantine` and every other folder carries the expected reason; assert nothing on disk changed.
  - The `managed_cleanup_loop` test passed on Windows and through Forge e2e.
    All six verdicts matched, the saved plan matched JSON output, and the root,
    config and external link target hashes matched before and after planning.
