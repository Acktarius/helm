## 1. SVN provider

- [ ] 1.1 Test and implement `svn` discovery, installed check and hidden process launch, including a missing-executable result.
- [ ] 1.2 Test and implement bounded `status --xml` parsing: content and property columns, missing versus deleted, tree conflicts, switched, externals, local locks, non-ASCII and spaced paths, partial-coverage limits.
- [ ] 1.3 Test and implement the explicit server check with out-of-date and lock-owner fields and a typed authentication failure.

## 2. Workspace and API

- [ ] 2.1 Test shared scans per working-copy root, paging, refresh coalescing and stale-generation rejection with a fake runner; count process launches.
- [ ] 2.2 Add `vcs.svn` settings, gate every entry point, and discard in-flight results when disabled.
- [ ] 2.3 Add the additive API commands, page query and event; update snapshots.

## 3. Frontends

- [ ] 3.1 Wire the changes view, server check, refresh and jump in `helm-cli`, desktop and TUI with the same text markers.
- [ ] 3.2 Show the SVN toggle in settings only when `svn` is installed.

## 4. Product loop

- [ ] 4.1 With a local `file://` repository created by `svnadmin`, check out a working copy, then: modify a file's content, change another's property only, delete one with `svn delete`, remove one from disk, add an unversioned file with spaces, add an external, and lock a file. From a nested folder, drive `helm-cli workspace` to open SVN changes in 2-row pages and assert every row and both state fields. Jump to the unversioned file. Run the server check and assert the lock owner. Disable SVN and assert no `svn` process runs.
- [ ] 4.2 Update running-helm and the user guide.
