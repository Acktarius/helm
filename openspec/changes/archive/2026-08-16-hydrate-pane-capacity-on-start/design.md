## Context

`Query::PaneChrome` deliberately reads only an existing `DriveCache` snapshot so ordinary rendering cannot touch a slow network mount. A cold desktop therefore has no capacity until `Query::Locations` performs the first probe. That query currently runs while `ShellState` owns the workspace mutex, so calling it during startup would make the whole desktop wait for the probe.

The fix crosses the platform cache, desktop shell, and frontend startup lifecycle. It must preserve the existing API contract and chrome-only refresh sequencing.

## Goals / Non-Goals

**Goals:**

- Start native drive discovery automatically after the window is usable.
- Keep workspace queries and cache-only pane chrome responsive while discovery is blocked.
- Deduplicate concurrent first reads of the shared cache.
- Present pending, known, and completed-unavailable capacity honestly.
- Refresh both panes without disturbing listing rows, cursor, filter draft, or scroll state.

**Non-Goals:**

- Periodic capacity polling or automatic refresh after startup.
- A new `helm-api` query, event, or capacity shape.
- Changing explicit Locations refresh semantics.
- Hotlist persistence, which follows as a separate change.

## Decisions

### Share the cache and probe outside the snapshot mutex

`DriveCache` will own an `Arc`-backed inner value. A dedicated probe mutex serializes native probes, while the snapshot mutex is held only to copy or replace cached data. `read()` checks the snapshot, takes the probe mutex, checks again, probes without the snapshot mutex, then publishes the result. `read_cached()` therefore remains a short non-blocking snapshot read even while another clone is probing.

This is preferred to probing while holding the existing snapshot mutex because pane chrome would otherwise block on `read_cached()`. It is also preferred to allowing duplicate probes because concurrent startup and Locations reads should preserve the cache's one-first-probe contract.

### Use a desktop-shell hydration command, not `Query::Locations`

The shell will expose one startup-only Tauri command. It copies a cloned drive-cache handle while briefly holding `ShellState`'s workspace mutex, releases that mutex, and runs `DriveCache::read()` through the runtime's blocking-worker facility. Its promise resolves after the shared snapshot is published.

This keeps product data in the existing cache and avoids adding a transport-neutral API concept for a desktop startup policy. The frontend registers no polling loop or event race: it awaits the one command asynchronously and then raises the existing pane-capacity revision.

### Treat pending as a presentation state

The frontend owns whether its one startup hydration request is pending. If pane chrome has no capacity while pending, the fixed-height strip says `Checking space…`. Known capacity always wins. After the request settles, absent capacity becomes `Space unavailable`.

The completion path reuses `refreshChrome()`, including its existing latest-wins and full-projection guards, so no listing window is replaced by a capacity-only response.

## Risks / Trade-offs

- **A native probe can remain blocked indefinitely** → it runs off the workspace lock, so the app remains usable and the strip honestly remains `Checking space…`.
- **The user opens Locations while startup discovery is still running** → the cache's probe mutex deduplicates the work; the Locations request may wait for that explicit data request, while unrelated cache-only reads remain immediate.
- **Worker startup or join fails** → the frontend ends pending state and shows unavailable capacity without failing workspace startup.
- **Cache synchronization changes affect all callers** → platform tests pin repeated-read, refresh, concurrent-first-read, and cache-only-during-probe behavior before desktop wiring changes.

## Migration Plan

This is an additive runtime behavior change with no stored-data or wire migration. Rollback is the prior cold-cache behavior; no user data needs conversion.

## Open Questions

None.
