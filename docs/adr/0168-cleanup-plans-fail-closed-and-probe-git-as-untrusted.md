# 0168. Cleanup plans fail closed and probe Git as untrusted

- **Status**: Accepted
- **Date**: 2026-12-04
- **Area**: Core, platform and safety
- **Related**: [archived change](../../openspec/changes/archive/2026-12-04-managed-cleanup-plan/proposal.md), [ADR-0164](0164-managed-folders-use-an-open-location-bound-lease.md), [ADR-0165](0165-tool-profiles-are-data-only-environment-maps.md), [managed folders plan](../managed-folders-plan.md)

## Context

Managed folders (ADR-0164) collect temp, scratch and worktree folders that people forget. A cleanup that later moves them aside must never take work someone still needs. That includes a running build, an open editor, uncommitted or unpushed Git work, or data reached through a link. The planner reads folders that any tool or person wrote, so their contents and any Git configuration inside them are untrusted.

## Decision

`helm-cli managed plan` only gives verdicts and never changes a folder; the one possible write is `--out`, which is refused inside managed folders. A folder can get `quarantine` only when it has a valid lease bound to its own path, is of a kind that allows quarantine, and is past retention. In addition, every safety check must pass: confinement, pins, lease, in use, open files, Git and `never_touch`. A check that fails or cannot run keeps the folder and states the reason. Configuration can add `never_touch` patterns but cannot turn a check off.

The planner is a pure function over facts gathered by probes. Those facts come from one process snapshot per plan and one bounded walk per candidate (no link following, 200,000 entries, 1 TiB). Git runs through the installed client as if the repository were hostile:
- no filters, no fsmonitor and no optional locks;
- no lazy fetch, and `GIT_*` overrides cleared;
- any unpushed ref (`rev-list --all --not --remotes`) blocks the folder;
- a repository without a working tree inside the folder blocks it, and so does a linked worktree registered outside the folder.

Open files are proven at apply time on Windows (`at_apply`). On Linux and macOS they are `best_effort`, with a 15-minute modification grace.

A saved plan (`helm.plan/v1`) carries folder identities, a BLAKE3 configuration revision and a one-hour expiry. Apply can then refuse a stale or altered plan.

## Alternatives considered

- **Age-only cleanup** (what most temp cleaners do) would remove active builds and unpushed work.
- **Trusting repository Git configuration** would let a folder run filters or hooks during planning.
- **Treating an unknown result as safe** would turn every unsupported probe into data loss.
- **libgit2 instead of the Git CLI** would add a dependency and still need the same hardening for worktrees and remotes.

## Consequences

Positive:
- A plan can be reviewed and saved, and each folder kept has a plain reason.
- Data loss needs every independent check to be wrong at once.

Negative:
- The rules are deliberately conservative. Reparse points and cloud placeholders, any repository with unpushed refs, and folders above the walk budget are always kept.
- The `read_dir` replacement race is left to the apply-time checks and rename in managed-folder-quarantine.

Neutral: the process probe and the cleanup walk are platform modules that later changes can reuse.

## References

- [cleanup-plan spec](../../openspec/specs/cleanup-plan/spec.md)
- [plan schema](../schemas/helm-plan-v1.schema.json)
- [running Helm: managed folders](../running-helm.md)
