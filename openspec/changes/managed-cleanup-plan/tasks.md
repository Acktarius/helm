## 1. Planner

- [ ] 1.1 Test verdicts on `FakeVfs` with the stepped clock: expiry, missing and invalid leases, cache kind, pins, `never_touch`; count evaluations.
- [ ] 1.2 Implement the planner and plan file with identities, config revision and expiry.

## 2. Probes

- [ ] 2.1 Process probe (id plus start time, working directory, executable) per OS behind a trait; fakes in `helm-testkit`.
- [ ] 2.2 Link and volume checks without following links, including descendants.
- [ ] 2.3 Git state through `helm-vcs`: dirty, unmerged, unpushed, unreachable detached HEAD.
- [ ] 2.4 Unsupported or failing probes block with a reason; test each.

## 3. API and CLI

- [ ] 3.1 Add the plan query; update snapshots; `helm-cli managed plan --out`.

## 4. Product loop

- [ ] 4.1 Through `helm-cli`, build a root with an expired session, a pinned folder, a folder holding a running child process, a folder containing a junction or symlink, a dirty Git worktree and a copied lease; assert only the expired session gets `quarantine` and every other folder carries the expected reason; assert nothing on disk changed.
