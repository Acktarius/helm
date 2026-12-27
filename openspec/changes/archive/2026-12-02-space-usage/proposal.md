## Why

Users want to see what eats the most space in the folder they are in (the WinDirStat question) and then act on it with the keys they already use: `F8`, `F6` and packing. Helm can size one folder with `Space`. It cannot size every subfolder at once, show progress, or remember the results when the user drills down. Total Commander's `Alt+Shift+Enter` covers the first part. `tc-daily-ergonomics` planned that command as a per-tab walk that forgets its results on navigation. This change replaces that plan with one remembered scan, so Helm keeps a single folder-sizing engine instead of two.

## What Changes

- **`Alt+Shift+Enter` → `select.calculate_all_dir_sizes`** starts a background **space-usage scan** of the active folder on a local disk. Pressing it again inside an already scanned tree rescans that subtree. A palette-only `select.clear_dir_sizes` cancels a running scan and forgets the results.
- **Live progress in the normal panel.** Each subfolder row shows `queued`, `scanning` with the bytes found so far, or its final total. The window also reports how many direct subfolders have finished.
- **A share of the folder total for every row**, folders and files alike, so a single large file stands out. Shares are hidden for totals that are incomplete, stale or zero.
- **Remembered results while drilling down.** Entering a scanned subfolder shows its child totals immediately, even mid-scan, with no second walk. Going back up is also instant. Both panes share the results. One scan is kept per workspace, in memory, for the session only.
- **Honest freshness.** Changes reported by the watchers of open folders, and changes made by Helm's own file operations, mark the affected branch and its ancestors stale. The window shows when the scan finished. Freshness for folders that are not open is best effort; a rescan fixes it.
- **Size sort fix.** A directory without a computed total sorts after directories with one, in both directions, instead of by its raw provider size.
- **Counting rules.** Logical file size. Symlinks and junctions are not followed and other volumes are not entered. Unreadable subtrees are reported as incomplete rather than counted as zero.
- **No cost when unused.** Without a scan, Helm allocates no usage state and does no usage work on listing, watch or window paths. Pane changes are limited to four small, separately tested seams. There is no new pane mode, sort mode, cursor rule or selection rule.
- **Amends `tc-daily-ergonomics`:** its `select.calculate_all_dir_sizes` requirement, `Alt+Shift+Enter` binding and related tasks move here.

## Capabilities

### New Capabilities
- `space-usage`: remembered recursive space-usage scans of a local folder. Covers scan lifecycle and progress, the retained directory tree and its memory bound, drill-down reuse, staleness, counting rules, the zero-overhead-when-idle guarantee, and the window decoration consumed by the frontends and `helm-cli`.

### Modified Capabilities
- `selection-model`: the directory size cache on listing rows may be refilled from a retained space-usage scan after navigation or Rescan, instead of always being discarded.
- `listing-engine`: size sort places directories without a computed total after those with one, in both directions.
- `frontend-api`: `WindowResult` gains an optional `usage` decoration, and the bus gains a query-recoverable `SpaceUsageChanged` invalidation.
- `keymap`: `Alt+Shift+Enter` binds to `select.calculate_all_dir_sizes`.

## Impact

- `crates/helm-core`:
  - New `usage` module: scanner, retained tree, decoration builder.
  - Two commands in the catalog and dispatch.
  - Small seams in `listing.rs`/`session.rs`: known-size lookup at insert, batched size apply, and composing the existing watch-observer slot.
  - Window decoration in the tab or workspace query path.
  - The `size_cmp` fix.
  - `default.toml` plus registry and keymap snapshots.
- `crates/helm-api`: additive `WindowResult.usage` types and the `SpaceUsageChanged` event; schema snapshot update.
- `apps/helm-cli`: the commands are reachable through `helm-cli workspace`; new product-loop integration test.
- `apps/helm-desktop`: Size column states and share bar, footer progress, chord forwarding.
- `apps/helm-tui`: the same, in text form.
- `openspec/changes/tc-daily-ergonomics`: the all-directory sizing parts are removed and point here.
- Docs: `docs/user-guide.md`, `docs/tc-migration.md`, and an ADR for the retained scan and its seams.
- No new dependencies.

## Decision record

- [ADR-0156: Retained workspace space-usage scan behind an optional core handle](../../../../docs/adr/0156-retained-space-usage-scan.md)
