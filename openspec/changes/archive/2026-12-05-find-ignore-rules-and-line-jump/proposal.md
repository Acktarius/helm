## Why

Searching a source tree with Find wades through `target/`, `node_modules/` and other build output, and a content hit only identifies the file. Developers need searches that follow the repository's ignore rules and land on the matching line.

## What Changes

- Add an explicit Find criterion, **Skip Git-ignored entries**, for roots inside a Git worktree. Ignored folders are pruned before listing. Tracked files are never skipped. Coverage reports how many entries were skipped by ignore rules.
- Record the line and column of the first content match on each hit and show it in results.
- Opening a hit in the viewer goes to that line. `F4` opens the external editor at that line when the editor has a configured line argument form.
- Add an optional editor line-argument setting with documented examples (VS Code, Notepad++, Vim).

## Capabilities

### Modified Capabilities

- `find-files`: Git ignore pruning as an explicit criterion with truthful coverage; per-hit line and column.
- `external-editor`: optional line-aware launch.

## Impact

- `helm-core` Find engine and criteria; `helm-vcs` gains a batched ignore query on the Git provider.
- `helm-platform` editor launcher accepts an optional line.
- `helm-api` additive criterion, hit fields and coverage reason (snapshot update).
- Find dialogs in desktop and TUI, `helm-cli find --skip-ignored`.
- Settings example and docs.

## Decision record

This change is recorded as ADR-0171 (`docs/adr/0171-find-git-ignore-and-line-jump.md`).
