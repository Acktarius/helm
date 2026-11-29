## Context

See `proposal.md` for motivation and `specs/space-usage/spec.md` for the behaviour.

Current state the design builds on:
- `select.toggle_size` (`Space`) walks one folder with the naive recursive `selection::compute_dir_size` on a spawned thread. Its result lands through `session::DirectorySizeHandle::apply`. That handle is epoch-guarded against Rescan id aliasing and calls `ListingTable::set_size`, which rebuilds the view **per call**. Jobs are held in `Workspace::size_jobs` and cancelled at the `navigate_tab` choke point.
- `ListingTable` keeps `size_cached` per entry (ADR-0149). `row_for` derives `Row::dir_size_computed` from it. `keeps_computed_dir_size` skips re-stats that change nothing visible: the Windows echo of a size walk.
- `size_cmp` compares raw `sizes` with no regard for `size_cached`. On NTFS an uncomputed directory reports 0, so it sorts by name in practice. On ext4 it reports 4096.
- Watchers are **non-recursive** and exist only for open tabs (`LocalProvider::watch` → `RecursiveMode::NonRecursive`). `WatchEventKind` is `Created | Modified | Deleted | Rescan`; renames arrive as `Deleted` + `Created`.
- `ListingSession` already has a single-slot, pre-patch watch observer (`on_project_places_watch`, called from `apply_watch_batch` before the patch). Today only project places use it, filtered inside the session to `.helm` / `places.toml`.
- `WindowResult` already carries optional overlays (`selection_context`, `quick_search`), attached in `Workspace::query_list_window`.
- Global, query-recoverable invalidations travel on `EventBus::global_sender` (`LocationsChanged { generation }`, etc., per ADR-0004).
- `Metadata.object_identity` carries `dev` on Unix, but only when birth time is available. It is `None` on Windows. Windows junctions and folder mount points are name-surrogate reparse points, which the local provider reports as symlinks.

## Goals / Non-Goals

**Goals:**
- Zero cost when idle: no allocation, no lookups and no hook calls until the first scan.
- Keep pane logic almost unchanged. All scan logic lives in one new module, `helm-core/src/usage/`. The pane, tab and listing code gains only the four seams listed under Decision 2, each with its own unit test.
- One sizing engine for "all subfolders". `Space` keeps its current single-folder path unchanged.

**Non-Goals (v1):**
- Remote providers (SFTP, SMB, archives), and size on disk, compression or hardlink dedup.
- A treemap or sunburst, a "Top N largest files" view, and a mixed file-and-folder "largest first" ranking. That ranking needs a new sort mode in `ListingTable`, which this change deliberately avoids. Size sort stays dirs-first, and file rows get share bars, so a large file still stands out among the files.
- Persistence across restarts.
- Making `Space` read from or feed the retained scan.

## Decisions

### 1. A self-contained `usage` module owned by `Workspace`

`Workspace` gains `usage: Option<Arc<UsageScan>>`. It is `None` until `select.calculate_all_dir_sizes` runs, and set back to `None` by `select.clear_dir_sizes` and by replacement. Every seam begins with that `Option` check. That check is the whole idle cost, and it is what the "idle workspaces do no usage work" scenario asserts, through a lookup counter compiled into tests.

`UsageScan` holds:
- **The retained tree.** A `Mutex<Tree>` of directory records in a flat `Vec<Dir>` indexed by `u32`. Each record holds the parent index, a name stored in one shared byte arena (`u32` offset and length), `own_bytes`, `total_bytes`, `pending_children`, the state, an `incomplete` flag, the generation it was written at, and a sorted child index range or a small child list. That comes to about 48–64 bytes per directory plus the name bytes. The tree keeps no file records.
- The root `VPath`, the provider `Arc`, the cancel flag, the run state, the finish time, and a `generation: AtomicU64` for events.
- A registry of `DirectorySizeHandle`s for open listings inside the tree, keyed by folder. It is filled at navigation and emptied when a listing is dropped.

*Alternatives considered:*
- **Per-tab scans**, as in `tc-daily-ergonomics`. Rejected: they are cancelled on navigation, which defeats drill-down.
- **Reusing the `FindSession` work queue.** Rejected: it would couple two features and Find's eight-worker default. The scanner's walk loop is about 100 lines.

### 2. The only pane seams: four small, tested hooks

1. **`size_cmp`** consults `size_cached` for directories. Uncomputed directories go last in both directions, which needs direction-aware placement, the same way `None` mtimes are handled today. This is a bug fix in its own right and gets its own test first.
2. **Known size at insert.** `ListingSession` gets an optional `known_dir_size: Option<Arc<dyn Fn(&VfsName) -> Option<u64>>>`. The table's insert paths (batch, `insert_sorted`, Rescan rebuild) call it only for directory entries, and only when it is `Some`. A hit sets `size` and `size_cached = true` inside the same insert, with no extra rebuild. That covers navigation, refresh, Rescan and watch re-inserts with one rule. The lookup returns only `done`, fresh totals.
3. **Batched apply.** `DirectorySizeHandle::apply_many(&[(VfsName, u64)])` resolves names under one lock, writes the sizes and rebuilds the view once. The existing `apply` stays as it is for `Space`.
4. **Watch observer composition.** The single `project_watch` slot becomes a general pre-patch folder-watch observer, and the `.helm` / `places.toml` filter moves out of the session into the project-places closure. `Workspace` installs one closure that calls project places and, when `usage` is `Some`, the usage hook. It does this in `arm_project_watches` and wherever that runs today, plus when a scan starts.

The window decoration is built in `Workspace::query_list_window` after the tab produces its window. It looks up one directory record, then that record's children by row name, so its cost is proportional to the window length (at most `len`), not the folder width.

*Alternative considered:* **a "space usage mode" on the tab with its own columns and sort.** Rejected: it adds per-tab state, mode transitions and restore logic, which is exactly the pane complexity this change must avoid. The decoration is present whenever a scan covers the folder, and gone after `select.clear_dir_sizes`.

### 3. Walking: two workers and roll-up on completion

- A shared LIFO work stack (`Mutex<Vec<u32>>` of directory record ids) with two worker threads; `WORKERS = 2` is a constant. LIFO keeps memory low and finishes deep branches early. The root's direct children are pushed first, so all of them are `queued` before any starts.
- Each worker calls `provider.list(path, ListOptions { max_workers: Some(0), .. })`, which keeps the provider's metadata work on the calling thread and so prevents nested pool oversubscription. It adds file sizes to `own_bytes`, creates child directory records (or counts them only, past the record limit, Decision 6), and pushes them.
- When a directory has no pending children, its total becomes `own_bytes` plus the sum of its children's totals. It is marked `done`, or `incomplete` if any child is incomplete or its own listing failed. Completion propagates up by decrementing the parent's `pending_children`. Bytes found so far for a `scanning` row are the running sum of its subtree, which is updated on the same propagation path, so it never decreases.
- Entries reported as symlinks are `excluded`; on Windows that covers junctions and folder mount points. On Unix, a child directory whose `object_identity` device differs from the root's, or is unknown, is `excluded` and counted separately from read failures.
- Cancellation is checked before each `list`, after it returns, and once per entry, matching `compute_dir_size`.
- Finished directories that have an open listing registered are queued for their parent folder's `apply_many`. A flusher, run by whichever worker crosses the 250 ms mark, or by the final completion, applies the queued totals and emits `SpaceUsageChanged { generation }` on `global_sender`. That gives at most four events per second plus one on completion.

*Alternative considered:* **CPU-count workers, as in Find.** Rejected for v1: disk-bound walks gain little beyond two workers on one volume and would compete with pane listings. The constant can be revisited once `helm-cli bench` numbers exist (task 7.2).

### 4. Rescan in place and generations

Running the command in a folder inside the tree starts a subtree rescan. The scan's generation is incremented. The subtree's records are reset to `queued` at the new generation, and its old total is remembered. When it completes, the difference between the new and old totals is applied to every ancestor. A worker result is accepted only if its record's generation matches, and a `stale` mark written at generation *g* is cleared only by a result written at a generation newer than *g*.

### 5. Staleness from the folder-watch observer

The usage hook receives the raw watch batch for an open folder *P* before the patch is applied. That ordering matters: the known-size lookup during the patch already sees the `stale` mark. The hook acts as follows:
- **`Deleted` of a child that is a `done`, fresh directory record.** Subtract its total from every ancestor and drop the record.
- **Any other `Deleted`, a `Created`, or a `Modified` of a non-directory.** Mark *P* and every ancestor `stale`.
- **`Modified` of a directory record.** Ignore it. On Windows this is the echo of the scan's own walk, and a real change below that directory is reported by its own watcher, if one is open.
- **`Rescan`.** Mark *P* and its ancestors `stale`.

There is no hook into `helm-ops`. In a dual-pane workflow both the source and the destination are open and watched. A copy into a folder that is not open is best effort and is covered by the rescan.

### 6. A memory bound by record count

`MAX_DIR_RECORDS = 1_000_000`, roughly 64–100 MiB worst case including names. Past the limit, newly discovered directories are walked and counted into their parent's totals, but get no record. The parent is flagged `detail_not_retained`. No least-recently-used eviction policy is needed in v1, because only one scan is retained and a rescan restores detail.

*Alternative considered:* **least-recently-used eviction of cold subtrees.** Deferred: it is more code paths for a case the limit already makes safe.

### 7. API shapes (additive, API v2)

```text
WindowResult.usage: Option<UsageWindow>
UsageWindow {
  scan: UsageRunState,            // Running | Finished | Cancelled
  finished_at: Option<i64>,       // unix ms
  detail_retained: bool,
  folder: UsageEntry,             // the folder's own total and state
  subfolders_done: u32, subfolders_total: u32,
  rows: Vec<Option<UsageEntry>>,  // aligned to WindowResult.rows; None for ".."
}
UsageEntry { state: UsageState, bytes: u64, share_bps: Option<u16>, approximate: bool }
UsageState = Queued | Scanning | Done | Incomplete | Excluded | Stale
Event::SpaceUsageChanged { generation: u64 }
```

`dir_size_computed` keeps its ADR-0149 meaning and is never set from a non-`done` state.

### 8. Frontends

- **Desktop**: the Size column renders `UsageEntry`:
  - a spinner with the bytes found so far while `scanning`;
  - a muted `≥` with the bytes for `incomplete`;
  - `~` for approximate;
  - a thin share bar after the size.

  The footer shows "12 / 38 folders · scanned 14:02". The app re-queries the visible window on `SpaceUsageChanged`, using its existing window refresh path.
- **TUI**: the same states as text: `queued`, `…1.4G`, `≥640M`, `~4.2G`. It adds a `████░ 42%` bar when the Size column is wide enough, and the same footer text.

## Risks / Trade-offs

- [Freshness is not airtight, because watchers are non-recursive and cover open tabs only] → The finish time is always shown, deletions in open panes stay exact, everything else is marked stale, and a rescan is one key away.
- [Unix filesystems without birth time give no `object_identity`, so cross-volume detection treats their child directories as `excluded`] → This is safe by default, since it never walks `/proc` and similar. It is visible as "excluded" in the UI. Exposing `dev` independently of birth time is a follow-up if users hit it.
- [OneDrive or cloud folders: listing a placeholder directory may fetch remote metadata] → File contents are never read. Placeholder files report their logical size, which is what v1 counts. Documented.
- [`known_dir_size` runs inside insert paths] → It is called only for directories and only when `Some`. It is covered by the existing listing benches, which `helm-cli bench --check` gates before and after (task 7.1).
- [Two workers may be slow on very wide or deep trees] → The constant is revisited only with bench evidence (task 7.2), never by guess.
- [A large retained tree uses memory] → The hard record limit, a single retained scan, and `select.clear_dir_sizes` frees it immediately.

## Migration Plan

This change is purely additive. It removes the all-directory sizing pieces from the unimplemented `tc-daily-ergonomics` change, so nothing shipped changes behaviour, except the `size_cmp` ordering of uncomputed directories, which is a bug fix with a test. Rollback is a revert. An ADR records the retained-scan model and the seams.
