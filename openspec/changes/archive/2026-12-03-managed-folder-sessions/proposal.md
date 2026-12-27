## Why

Every tool and agent picks its own temp, cache and build folders, so outputs land at drive roots and parallel agents collide. Sharing one Cargo target folder between worktrees corrupts builds; separate ad hoc targets fill the disk. Users need one place that hands each session its folders and environment, and a way to teach Helm about a new tool without waiting for a release. Plan: [managed-folders-plan](../../../../docs/managed-folders-plan.md), increment 2.

## What Changes

- **Tool profiles** are data files that map one tool's folders and environment variables to roots and kinds. Helm bundles profiles for common tools (cargo, sccache, npm, pnpm, jest, vitest, playwright, pip, uv, gradle, go); users add or replace profiles by id in `profiles/<id>.toml`. Users choose which profiles are active in `managed.toml`.
- Profile templates use a fixed vocabulary: `{scratch}`, `{caches}`, `{tmp}`, `{repo}`, `{worktree_hash}`. Profiles cannot name programs or hooks.
- `helm-cli managed env --shell pwsh|bash|zsh|fish|cmd|json [--repo <path>]` creates a session folder with a lease in an allocate root and prints `TMP`, `TEMP`, `TMPDIR`, `HELM_SESSION_DIR` and the active profiles' variables for that shell. With a repository, Cargo gets one target folder per worktree.
- `helm-cli managed close <session>` records that a session ended.
- `helm-cli managed profiles list|enable|disable [--json] [--dry-run]`, with detected tools marked, so people and agents turn tools on without editing files. Each bundled profile carries a plain-language description.

## Capabilities

### New Capabilities

- `tool-profiles`: data-only tool profiles, their template vocabulary and validation.
- `managed-sessions`: session folders and environment export for shells and agents.

## Impact

- `helm-core`: profile loader and validator, template expansion, session allocation.
- `helm-api`: additive session commands (snapshot update).
- `helm-cli`: `managed env` and `managed close`.
- Docs: bundled profiles, `profiles/example.toml.example`, shell snippets, a direnv snippet, example agent hooks for Claude Code, Codex and Cursor, and an `AGENTS.md` block.

## Decision record

[ADR-0165](../../../../docs/adr/0165-tool-profiles-are-data-only-environment-maps.md): tool profiles are data-only environment maps.
