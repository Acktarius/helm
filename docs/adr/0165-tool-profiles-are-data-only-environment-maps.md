# 0165. Tool profiles are data-only environment maps

- **Status**: Accepted
- **Date**: 2026-12-03
- **Area**: Core, configuration and file formats
- **Related**: [archived change](../../openspec/changes/archive/2026-12-03-managed-folder-sessions/proposal.md), [ADR-0164](0164-managed-folders-use-an-open-location-bound-lease.md), [managed folders plan](../managed-folders-plan.md)

## Context

Every tool and agent picks its own temp, cache and build folders, so output lands at drive roots and parallel worktrees share or duplicate build folders. Helm should point each tool at managed locations, and users must be able to teach Helm about a new tool without a release. Whatever describes a tool is shared between people and its output is evaluated by shells, so it must not become a way to run code.

## Decision

A tool profile is a TOML file that only maps environment variables to paths and labels repository folders. Helm bundles profiles for common tools and a user profile with the same id replaces a bundled one whole. Profiles have no program, argument or hook keys. Each variable value starts with `{scratch}`, `{caches}` or `{tmp}` and may use only `{repo}` and `{worktree_hash}` besides; after expansion it must stay inside its managed location without passing through links. Variables Helm or the OS owns (`PATH`, `HOME`, `TMP`, `HELM_SESSION_*` and similar) are reserved. When two enabled profiles set the same variable, the later one in `managed.toml` wins.

`helm-cli managed env` creates a leased `tmp` session folder (ADR-0164) and prints assignments for one shell (pwsh, bash, zsh, fish, cmd) or JSON. Helm never applies the environment itself; the caller evaluates the output. Quoting is per shell and covers every quote character the shell recognises; cmd output refuses values it cannot represent. `managed close` stamps the lease's `ended` time once.

## Alternatives considered

Profiles that run setup commands would make a shared profile file equivalent to a script. Helm launching the tool itself is planned separately (`managed-exec`) and stays optional. Writing shell rc files or tool config files would change state outside managed locations and be hard to undo.

## Consequences

Positive: new tools need only a data file; agents and hooks get one session folder and per-worktree caches from one command. Negative: a tool with no documented environment variable gets only folder labels; tools whose variables change between versions (pnpm 10 vs 11) need a user profile. Neutral: the session lease's `session` and `ended` fields are part of the lease contract.

## References

[tool-profiles spec](../../openspec/specs/tool-profiles/spec.md), [managed-sessions spec](../../openspec/specs/managed-sessions/spec.md), [session setup guide](../managed-session-setup.md).
