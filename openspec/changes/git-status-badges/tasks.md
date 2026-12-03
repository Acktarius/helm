## 1. Markers

- [ ] 1.1 Test marker lookup and folder rollups from a scan result, including renames, conflicts and paths with non-ASCII and case-only differences on Windows.
- [ ] 1.2 Test and implement the visible-window ignore batch with caching per directory and generation; count Git launches while scrolling.

## 2. Core and API

- [ ] 2.1 Attach optional markers to listing windows without delaying them; add pane state and the invalidation event; update snapshots.
- [ ] 2.2 Trigger rescans from watch events, `.git/HEAD` and `.git/index` changes, focus return and refresh; prove stale scans cannot overwrite newer state.
- [ ] 2.3 Add `vcs.git_dim_ignored`, gated by `vcs.git`, settable as `helm-cli settings set vcs.git_dim_ignored <bool>`. Desktop: a nested row inside the Git card in `VcsSection.tsx` (Settings → Version control), label **Dim ignored files**, `data-setting-id="vcs.git-dim-ignored"`, with a two-row pane preview (tracked vs ignored file; dim by text colour, not opacity), disabled with "Needs Git integration." while Git is off; add its search entry and test rows.

## 3. Frontends

- [ ] 3.1 Render markers and header state in desktop and TUI, and in `helm-cli ls`.

## 4. Product loop

- [ ] 4.1 In a temp repo with a clean, a modified, a staged-and-modified, an untracked, a conflicted and an ignored entry, plus a changed file two folders down, drive `helm-cli workspace`: the first window returns before the scan, then markers and the folder rollup match after the event; an external `git add` plus refresh updates the marker; with Git disabled no markers appear and no Git process runs; an SFTP or archive pane never starts Git.
- [ ] 4.2 Add a 100k-file listing budget to `helm-cli bench --check`; update docs.
