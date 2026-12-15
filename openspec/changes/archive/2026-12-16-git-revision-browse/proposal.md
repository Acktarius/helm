## Why

Only a dual-pane file manager can put an old version of a project next to the current one and use ordinary file tools on both. Developers want to inspect a release tag, compare a configuration file across versions, or copy one historical file out without changing their checkout.

## What Changes

- A command opens a commit, branch or tag as a read-only folder in the opposite pane, at the same relative folder when it exists there. Branches and tags are resolved to a fixed commit when opened; the header shows the name and short commit ID.
- The revision folder works with View, Quick View, Find, File Diff, Copy out (`F5`) and Directory Sync's content comparison. It refuses every write.
- Directory Compare (`Shift+F2`) between two revisions of the same repository compares Git object IDs, so unchanged files are never marked newer. Against a disk folder it marks only files unique to either side and points to Sync's content comparison for the rest.
- Submodules show as opaque entries. Git LFS pointer files show as pointers, labelled. Objects missing from a partial clone are reported, never fetched.

Stash browsing is deferred.

## Capabilities

### New Capabilities

- `vcs-git-revision-vfs`: Read-only Git revision trees as a VFS provider with pane routes.

### Modified Capabilities

- `directory-compare`: entries from the same revision source compare by content identity.

## Impact

- `helm-vcs` gains a read-only provider implementing the `helm-vfs` provider trait, backed by `git ls-tree` and a long-lived `git cat-file --batch`.
- `helm-core` pane routes, mount table and compare logic; `helm-api` additive route kind, optional entry content identity and command (snapshot update).
- Desktop, TUI and `helm-cli` revision picker and header.
- An ADR for revision reads through the Git executable rather than a library, with the measurement that justified it.

## Decision record

This change is recorded as [ADR-0203](../../../../docs/adr/0203-read-git-revisions-via-git-cli-and-batch-cat-file.md).
