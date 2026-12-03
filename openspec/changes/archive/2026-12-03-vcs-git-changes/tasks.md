## 1. Git provider

- [x] 1.1 Test and implement direct Git discovery and status parsing.

## 2. Workspace and frontends

- [x] 2.1 Test shared scans, paging, refresh, and generation checks.
- [x] 2.2 Wire navigation and the changes view in CLI, desktop, and terminal.
- [x] 2.3 Verify the throwaway Git repository scenario through the workspace CLI.

## 3. Integration settings

- [x] 3.1 Persist an independent Git toggle and show it only when Git is installed.
- [x] 3.2 Gate each invocation and discard results when Git is disabled. Verify disabling and enabling again through the product.


## Verification

- Native Windows provider tests and Clippy passed. They cover porcelain records, unrepresentable names, stale paging after refresh failure, coalescing, cache bounds, and cancellation.
- The native Windows CLI product loop passed with a real repository, including its recorded Forge E2E run. It verified three rows across two pages, exact cursor placement, an unchanged other pane, external staging and refresh, rename detection despite repository configuration, worktree reuse across nested paths, ignored output, and listing with Git unavailable.
- The CLI also verified that disabled dispatch rejects open, refresh, and jump without invoking Git, that disabling discards results, and that re-enabling starts a fresh scan.
- The public API snapshot passed. The Unix-only raw filename identity and symlink cases require execution on a Unix host.
- The native TUI build check, desktop typecheck, and desktop settings and toolbar tests passed. A native WebView2 smoke test enabled Git from General settings, opened a real repository, refreshed, jumped to a file, and disabled Git again. A Windows ConPTY smoke test verified open, refresh after an external change, and jump after the refreshed rows appeared.

## Final review regressions

- Desktop DOM tests verify that delayed paging preserves the displayed rows, refresh status and errors remain visible for nonempty results, and inactive rows cannot jump.
- The TUI test verifies that Enter stays inactive after requesting a refresh and cannot use a revision that has not been painted.
- The provider test verifies that another worktree's request cannot replace a queued refresh for a retained root.
- The native Windows Forge product loop verifies that a junction shares the physical worktree's scan, jump selects the exact file through the visible route, and a pane refresh preserves that route and the other pane.
- Git also lists untracked files below a junction inside the repository. The CLI regression reproduced the rejected jump and now verifies the file cursor, visible route through both junctions, and other pane.
