## Context

The existing core joins SMB mounts, saved shares and discovery in workspace/network_shares.rs. NetworkPlaces.tsx renders that model inside LocationsOverlay. Existing discovery is cached and advisory; the current file tab always owns a listing session and session.toml is path-based. This slice makes network exploration a first-class route while retaining existing connection forms.

Predecessors: workspace-shell-redesign and workspace-operations-redesign must finish and sync before implementation. See [proposal](proposal.md), [NETWORKING](../../../../design/workspace-refresh/NETWORKING.md) and [plan](../../../../design/workspace-refresh/PLAN.md).

## Goals / Non-Goals

**Goals:** useful known-place switching, bounded network/server browsing, honest discovery, exact endpoint/mount actions, preserved file tabs and headless proof.

**Non-Goals:** saved ID migration, the unified editor and global attempt lifecycle, unavailable remote restore and new protocols. Existing setup remains reachable during this intermediate release; the connections slice replaces it next.

## Decisions

### 1. Use typed core routes, not fake file entries

A tab owns a route: File, Network catalogue or SMB Server. A live File route owns its ListingSession/cursor/selection; catalogue routes own their stable row cursor and bounded query parameters, not fake directory entries. History stores typed routes and retains the existing bound. Existing file commands remain unchanged for File routes and refuse catalogue contexts in core, so old hidden file selections cannot be copied, deleted, dragged or opened.

Browse network creates or focuses a Network-origin tab in the invoking pane. Server drill-in and opening a share use that tab; Back returns through typed history. Another file tab and the opposite pane retain their state. A route-origin marker permits deliberate reuse even after drilling into a server; never replace an unrelated file tab by guessing from a title.

Alternative: a larger popup. Rejected because it still interrupts file-pane context and encourages nested actions. A frontend-only route was rejected because CLI/TUI and command availability would disagree.

### 2. Project a bounded catalogue from current facts

Reuse canonical endpoint and mount identity in core. Saved & connected contains one row per justified endpoint, explicit aliases in details, and separate mount instances where ambiguous. Nearby contains service endpoints with Found nearby/Previously seen observation, never inferred Online. The later connection-record ID migration cannot change an endpoint row's ID.

Default catalogue window 64, maximum 256; length zero gives counts, oversize returns a typed error. Preserve the current 128-server/256-share cache bounds and 15-second default browse budget. Filter before windowing within retained data, report truncation rather than pretending to search excluded entries, and return snapshot/order generation for stable paging. No network or capacity I/O on queries or switcher open.

Alternative: duplicate merging/filtering in each frontend. Rejected because exact identity and bounded work are product contracts.

### 3. Keep discovery shared and browse explicitly

The one workspace discovery worker gains bounded observation generation/timestamps if needed. Explicit Refresh requests one coalesced bounded round; Stop search detaches this view's interest without stopping another subscriber or shutting down workspace discovery. Preserve known saved/mounted rows and successful discovery results after partial errors. Empty success, no filter matches, unavailable helper and failed enumeration are distinct.

Share browse runs in a bounded worker outside the workspace lock and reconciles by server/request generation. Existing connection/open commands are reused with captured tab/route generation guards; no stale response may overwrite a newer route. The next slice generalizes these guards into shared attempts rather than adding a competing browser connect loop.

### 4. Keep controls compact and capability-driven

Switcher: This device / Saved / Other connected, deduplicated by endpoint with pinned Browse network / Connect to server / Manage saved. Share view: short Share/Status columns, overflow menu, manual entry, Back/Refresh/filter and full address only in details/copy. Multiple mounts open an explicit choice; unsupported protocols explain external or OS setup without a Connect claim. Use existing gateway, keymap, semantic colors and pane state tokens.

N01–N05, N17, N19, N22 are this slice's evidence map. At 25% split move protocol to a second line and secondary tools to overflow; do not horizontally overflow the workspace. Catalogue tables use arrow/Enter/context menu with stable focus, and Alt+F1/F2 keep their original pane targets.

## Risks / Trade-offs

- Route changes touch many exhaustive consumers → update API snapshots, TypeScript and TUI at the same time; legacy file queries return a typed not-file-route result for catalogues.
- Duplicate host aliases → retain conservative canonical identities; never join by friendly label or guess DNS equivalence.
- Background worker still holding the workspace mutex → gate on local command completion while a fake remote browse is held, not a wall-clock assertion.
- Partial catalogue search → expose retained bounds and manual address entry instead of inventing completeness.
- Generated visual differences → apply NETWORKING's enumerated corrections, latest visual contract and native comparison evidence.

## Migration Plan

Write a new session schema version after reading both the legacy version and new typed routes. Carry every legacy file path, basename selection/cursor, sort/hidden preference, quick-view flag, active index and bounded history. File routes record trustworthy remote endpoint plus relative path when known; raw legacy paths do not become guessed endpoints. The recovery slice will use that intent, but this slice retains current remote-fallback behavior.

Use atomic store writes and a pre-migration backup on first successful conversion; malformed or unknown schemas fail visibly without overwriting. Document downgrade: older binaries require restoring the backup and lose later route edits; never silently erase new routes to claim backward write compatibility. No credentials enter session state. Allocate an ADR only when the route boundary is implemented and archived.

## Open Questions

No unresolved product choice blocks implementation. Inventory existing platform discovery timestamp/error support and fixture control points in task 1; fill missing bounded fields within this scope. If a required native acceptance route needs new infrastructure, identify that separate work per AGENTS.md rather than silently adding it.

## Verification

CLI must open distinct fixture SMB shares and assert different marker contents, target-tab identity, sibling preservation and catalogue bounds. Native acceptance covers N01–N05/N17/N19/N22, keyboard/menu focus, interrupted browse, unsupported services and small splits. Record actual e2e results in tasks/evidence; planning e2e is notApplicable because no runtime has changed.
