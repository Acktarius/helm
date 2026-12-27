## Why

Users want expired folders cleaned up, but deleting the wrong folder (one a process still uses, one with unpushed work, one reached through a link) loses data. Before Helm changes anything, it must decide safely and show exactly what it would do and why. Plan: [managed-folders-plan](../../../../docs/managed-folders-plan.md), increment 3.

## What Changes

- A planner that gives each managed folder a verdict, `keep`, `quarantine` or `report-only`, with the reasons and the expected space.
- Fixed safety checks in code that no configuration can switch off: confinement, links, pins, lease validity, live processes, open files, Git state.
- `helm-cli managed plan [--out plan.json]` writes a plan: exact folder identities, actions, reasons, bytes, the configuration revision and an expiry. Nothing is changed.
- Configuration may add `never_touch` patterns; it cannot remove or weaken a check.

## Capabilities

### New Capabilities

- `cleanup-plan`: verdicts, safety checks and saved plans.

## Impact

- `helm-core`: pure planner tested on `FakeVfs` with the stepped clock.
- `helm-platform`: process, open-file and link probes per OS behind traits, faked in `helm-testkit`.
- `helm-vcs`: worktree state (dirty, unmerged, unpushed, unreachable detached HEAD) through the installed Git.
- `helm-api` additive plan query (snapshot update); `helm-cli managed plan`.

## Decision record

[ADR-0168](../../../../docs/adr/0168-cleanup-plans-fail-closed-and-probe-git-as-untrusted.md): cleanup plans fail closed and probe Git as untrusted.
