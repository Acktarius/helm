## 1. SVN provider

- [x] 1.1 Test and implement `svn` discovery, installed check and hidden process launch, including a missing-executable result.
- [x] 1.2 Test and implement bounded `status --xml` parsing: content and property columns, missing versus deleted, tree conflicts, switched, externals, local locks, non-ASCII and spaced paths, partial-coverage limits.
- [x] 1.3 Test and implement the explicit server check with out-of-date and lock-owner fields and a typed authentication failure.

## 2. Workspace and API

- [x] 2.1 Test shared scans per working-copy root, paging, refresh coalescing and stale-generation rejection with a fake runner; count process launches.
- [ ] 2.2 Add `vcs.svn` settings, gate every entry point, and discard in-flight results when disabled. Mirror Git: `Query::SvnSettings { installed, enabled }` and `Command::SetSvnEnabled { enabled }` (refused with `SVN is unavailable` when `svn` is missing), `[vcs] svn = false` in `crates/helm-core/settings.toml.example`, and `helm-cli settings` / `settings set vcs.svn <bool>` routed through that command, as `vcs.git` is.
- [x] 2.3 Add the additive API commands and page query (polled while refreshing, as Git Changes is); update snapshots.

## 3. Frontends

- [ ] 3.1 Wire the changes view, server check, refresh and jump in `helm-cli`, desktop and TUI with the same text markers.
- [ ] 3.2 Desktop: fill the SVN slot of `VcsSection.tsx` (Settings → Version control): pass `svn={svnSettings()}` and `onSvnChange` from `SettingsOverlay.tsx`/`main.tsx`. The SVN card, copy (incl. the TortoiseSVN hint), rollback and `data-setting-id="vcs.svn"` already exist. Add the `vcs.svn` search entry (section `vcs`; keywords svn, subversion, tortoise, tortoisesvn, vcs.svn, working copy) and extend `VcsSection.dom.test.ts` and the `settingsSearch.test.ts` contract table. TUI: a Settings key beside Git's `Ctrl+G`.

## 4. Product loop

- [x] 4.1 With a local `file://` repository created by `svnadmin`, check out a working copy, then: modify a file's content, change another's property only, delete one with `svn delete`, remove one from disk, add an unversioned file with spaces, add an external, and lock a file. From a nested folder, drive `helm-cli workspace` to open SVN changes in 2-row pages and assert every row and both state fields. Jump to the unversioned file. Run the server check and assert the lock owner. Disable SVN and assert no `svn` process runs.
- [ ] 4.2 Update running-helm (settings field row and the "For agents" table under Git Changes, or an SVN twin of it) and the user guide's Version control paragraph.
