## Why

The owner works in SVN working copies every day. Git Changes covers Git only, so SVN changes, conflicts, locks and externals still need TortoiseSVN or the command line.

## What Changes

Add a read-only, paged SVN changes view to the workspace CLI, desktop and terminal UI, matching the Git Changes interaction:

- Open from any nested local folder in a working copy. Show working-copy root, URL and revision range in the header.
- Show content and property states separately, plus added, replaced, deleted, missing, unversioned, conflicted, tree-conflicted, obstructed and incomplete paths.
- Mark external boundaries and switched paths. Show a local lock token where the working copy holds one.
- On explicit request only, contact the server to report out-of-date paths and current lock owners.
- Refresh, page and jump to an existing file through the owning pane.
- Persist an independent `[vcs] svn` preference, off by default, shown only when an `svn` executable is installed.

No SVN mutations (update, commit, revert, lock, unlock) and no remote repository browsing.

## Capabilities

### New Capabilities

- `vcs-svn-changes`: Working-copy-wide SVN status, explicit server check, refresh and navigation.

## Impact

- `helm-vcs` gains an SVN provider beside Git. The scan cache and paging rules follow ADR-0162; status types stay SVN-specific.
- `helm-core` settings gain `vcs.svn`; workspace dispatch checks it before any SVN process starts.
- `helm-api` gains additive SVN changes commands and a page query that clients poll while a scan runs, matching Git Changes (snapshot update).
- `helm-cli`, `helm-desktop` and `helm-tui` gain the view and settings toggle.
- Docs: running-helm and user guide.

## Decision record

This change is recorded as ADR-0167 (docs/adr/0167-run-svn-through-the-installed-client-with-an-explicit-server-check.md).
