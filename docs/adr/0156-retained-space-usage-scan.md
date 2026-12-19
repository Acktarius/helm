# 0156. Retained workspace space-usage scan behind an optional core handle

- **Status**: Accepted, scan ownership and replacement amended by [ADR-0212](0212-retain-one-space-usage-scan-per-pane.md)
- **Date**: 2026-12-02
- **Area**: `helm-core` (`usage`, `listing`, `workspace`, `keymap`), `helm-api`, `helm-cli`, `helm-desktop`, `helm-tui`
- **Related**: `openspec/changes/archive/2026-12-02-space-usage/`, ADR-0002, ADR-0004, ADR-0010, ADR-0140, ADR-0149

## Context

Answering "what takes up the most space in this folder?" inside Helm's normal dual-pane file panel (`Alt+Shift+Enter`, Total Commander's recursive directory-size shortcut) requires walking local trees in the background, reporting live per-folder progress and proportional shares on both files and folders, and keeping results available across drill-down without walking the same subtree twice. At the same time, P1 forbids paying listing, watch, or window-query overhead when the feature is idle, and forbids unbounded memory growth on huge trees or spawning per-directory worker storms that starve interactive pane listings.

## Decision

Space usage SHALL live in a self-contained `helm-core::usage` module held behind `Workspace.usage: Option<Arc<UsageScan>>` (at most one retained scan per workspace, shared by both panes and all tabs, never persisted across restarts). When `Workspace.usage` is `None`, listing enumeration, watch handling, and `Query::ListWindow` perform zero space-usage work and emit no `WindowResult.usage` decoration.

1. **Bounded arena and fixed concurrency.** `UsageTree` stores compact per-directory records only (never per-file records), capped at `MAX_DIR_RECORDS = 1_000_000`; directories discovered past the cap still roll into ancestor totals while marking their enclosing folder `detail_not_retained`. `UsageScan` uses a fixed two-worker LIFO pool (`WORKERS = 2`) calling `VfsProvider::list` with `ListOptions { max_workers: Some(0) }` so recursive scans never spawn nested listing pools or starve interactive listings.
2. **Coalesced progress and strict lock order.** A 250 ms coalesced flusher caps `Event::SpaceUsageChanged` to at most four updates per second (with an unthrottled terminal flush and a deduplicated trailing timer) and pushes completed totals into open listings in one batched `DirectorySizeHandle::apply_many` rebuild. All listing updates, clears, and rescan starts serialize under `apply_guard` with the strict lock order `apply_guard < ListingTable < UsageScan::tree < leaf locks` (`flusher` / `queue`), preventing a late completion from restoring `dir_size_computed` on a cleared, cancelled, or stale directory.
3. **Honest states, counting, and watch tracking.** Only `Done` totals set `Row.dir_size_computed = true` (ADR-0149), keeping `Queued`, `Scanning`, `Incomplete`, `Excluded`, and `Stale` rows out of known selection totals and ordered last (name-ascending tie-break) under Size sort in both directions. Symlinks, Windows junctions/mount points, and other volumes are marked `Excluded` without descending. Open local tab watches attach a pre-patch observer (`WatchBatchObserver`) without spawning a recursive filesystem watcher: deleting a fresh `Done` directory subtracts its exact total from ancestors, `Created`/`Modified` (file)/`Rescan` mark ancestors `Stale`, and Windows directory `Modified` echoes are ignored. Pressing `Alt+Shift+Enter` inside a retained subtree performs a generational in-place rescan with exact ancestor delta propagation (compacting idle tombstones first); outside the tree or at capacity on an unretained folder, it cancels and replaces the scan.
4. **Additive wire contract.** `helm-api` adds `UsageRunState`, `UsageState`, `UsageEntry`, `UsageWindow`, optional `WindowResult.usage` (`#[serde(default, skip_serializing_if = "Option::is_none")]`, boxed to keep `QueryResult` compact), `Event::SpaceUsageChanged { generation }`, and `ApiErrorKind::SpaceUsageUnsupported` (local disks only). `default.toml` binds `Alt+Shift+Enter` to `select.calculate_all_dir_sizes`; `select.clear_dir_sizes` stays palette- and CLI-only.

## Alternatives considered

- **Reusing per-directory `select.toggle_size` jobs for every visible subfolder** — rejected because it cannot retain child subtrees for instant drill-down, lacks shared worker bounding, and would trigger one view rebuild per subfolder.
- **Persistent on-disk size index or recursive filesystem watcher** — rejected because it imposes continuous background I/O and memory cost even when the user never asks for space usage, violating the zero-idle-cost requirement.
- **Chosen** — one opt-in, in-memory, record-capped `Option<Arc<UsageScan>>` owned by `Workspace`, driving batched listing updates and additive `WindowResult.usage` decoration.

## Consequences

### Positive

- Zero listing, watch, or window-query overhead when idle (`Workspace.usage.is_none()`), verified by post-change release `bench --check` showing no regression.
- Instant drill-down across both panes without redundant provider walks; 10 000 local subfolders scan in ~1.88 s on a Windows NTFS VM with `WORKERS = 2` and 10 001 retained records.
- Uniform behavior across `helm-cli` (P2), Desktop, and TUI with identical state semantics, local-time footers, and invalidation-only `SpaceUsageChanged` refreshes.

### Negative

- External modifications in closed subfolders (not watched by any open tab) are not detected until the user rescans.
- On Unix, cross-volume exclusion compares the device component of `Metadata::object_identity`, which is populated only when the filesystem reports birth time (`stx_btime` / `st_birthtime`). On Unix filesystems without birth time, same-volume subdirectories lack `object_identity` and are conservatively marked `Excluded`. **Follow-up:** populate a separate device id (`st_dev`) on `Metadata` or query `dev` independently of birth time if Unix filesystems without birth time need full traversal.

### Neutral

- Extends `helm-api` additively with serde defaults so existing payloads without `usage` continue to deserialize.

## References

- Archive: `openspec/changes/archive/2026-12-02-space-usage/`
- Benchmarks: `docs/benchmarks.md` (§ Space usage)
- Related ADRs: ADR-0002 (bounded windows), ADR-0004 (invalidation-only events), ADR-0010 (headless workspace boundary), ADR-0140 (in-place watch reconcile), ADR-0149 (`dir_size_computed`)
