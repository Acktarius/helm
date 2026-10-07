## Context

The existing desktop picker queries the complete ordered hotlist and dispatches `hotlist.go` by name. Core derives Add current's name from the last path segment, then overwrites matching names; the v1 TOML store rejects duplicate names. The new design replaces this identity rule while retaining core ownership and immediate durable saving from ADR-0078.

Order 8b follows completed and synced `workspace-find-redesign`, including the final network browser/connections/recovery chain. Implementers must reconcile those final route and connection types before coding. This change supplies shared behavior, CLI proof and the desktop experience; order 9 owns full terminal picker presentation. Neither the browser preview nor creating these artifacts completes implementation or visual acceptance.

## Goals / Non-Goals

**Goals:** quick keyboard/mouse access; predictable saved ordering; duplicate-label safety; bounded whole-collection search; direct paths; session recents; explicit pane/tab targets; durable remote subfolders; accessible save/manage/recovery; one shared implementation across frontends.

**Non-goals:** folder pairs, default sidebar/favorites strip, imports/sync, OS-wide shortcuts, frequency ranking, persistent recents, live remote completion and copy/move destination integration. No new provider, authentication system, indexing service or dependency is selected.

## Decisions

### 1. One change, several complete implementation sections

Storage, query identity, navigation intent and desktop controls share a migration and acceptance boundary. Deliver them in sections with focused tests and CLI proof; archive once the complete desktop flow and shared consumers pass. Separate OpenSpec changes would add intermediate wire/store compatibility states without independent user outcomes.

TUI remains a separate existing redesign because terminal rendering has its own layout and acceptance contract. This change updates its shared consumer, store errors and command availability; the TUI change consumes the final query service to implement its picker and management views. No requirement in 8b waits for 9, avoiding a dependency cycle.

### 2. Favorite identity is independent of display name

A core-owned record has an opaque stable ID, label, typed target, order, optional group ID, optional unique alias and optional quick-key slot 1–9. Groups have IDs, names and order; only one level is supported. Duplicate labels are valid; alias comparison uses documented Unicode lowercase normalization without changing path case. Paths use lossless core values, not display strings.

Targets are local folder routes, saved-connection ID plus provider-relative path, or retained unresolved legacy targets needing repair. Archive members and non-filesystem routes cannot be newly saved in this slice unless the completed route contract already provides a durable folder identity; otherwise return a typed unsupported-target result. Preserve any such legacy entries for repair, never discard them.

Add uses the explicitly captured folder and returns an existing record for the same typed target without changing it. Existing migrated aliases to the same target remain valid; return the first in saved order for repeated Add and let management address each by ID. Edits cannot silently replace another record; rename does not touch the filesystem. Group removal moves entries to Ungrouped; remove favorite affects only the shortcut and provides a revision-checked Undo token.

Alternative: keep unique names and generate labels like `src (2)`. Rejected because labels would still identify mutable records and remote reconnection would still depend on path strings.

### 3. A transactional v2 store preserves existing data

Keep `data_dir()/hotlist.toml` and `HELM_HOTLIST_FILE`. An absent version explicitly means **v1**, not whichever version is newest. Load v1 with its original validation rules, migrate under the store's transaction lock and write persistent IDs once. Preserve every name/path/order, including deliberate same-target aliases, and create an exclusive recoverable pre-migration backup before publishing v2. Unresolvable legacy remotes remain repairable records.

V2 validates record/group IDs, references, aliases, quick keys, target variants and revisions. Initial bounds: 10,000 favorites, 256 groups, 256 UTF-8 bytes per label/group name, 64 bytes per alias, 64 KiB per encoded target, and 16 MiB per store file. Limits apply before allocation/parsing where possible; oversized legacy input is preserved and reported, never truncated during migration. Examples document schemas, limits, root resolution and errors.

Serialize read/validate/mutate/write across cooperating processes with the repository's existing platform file-lock primitive (or standard-library locking where supported by the pinned Rust version), a unique temporary sibling and atomic replacement. Acquire/wait off the workspace/UI critical path with a bounded busy error. Reload while holding the lock; explicit edits include expected revision, so stale editors cannot overwrite a newer save. Publish live state only after durable success. Detect external file changes and refresh cached snapshots without rereading storage on every search; document that noncooperating text editors cannot honor the app lock.

Undo is a bounded last-mutation record in the active workspace, usable only against the expected resulting store revision; report conflicts instead of reverting intervening edits. A read failure preserves last valid data and diagnostics, and prevents mutation until recovered. Atomic rename alone was rejected because it cannot prevent two read/modify/write clients from losing updates.

### 4. Core owns a deterministic folder query

Expose paged stored favorites and a combined folder-navigation query over favorites, up to 200 session recent destinations and live tab metadata. Default window 50, maximum 200, query text at most 1,024 UTF-8 bytes; include total/more, store revision, query token and stable result IDs. Matching covers the full accepted collection before paging. Stale pages/replies cannot silently mix revisions.

Empty All view starts with user-ordered favorites and up to five deduplicated recents; open tabs have their own filter and join typed searches. Nonempty searches require every word across label, alias, group and displayable path segments. Exact alias/name matches lead, then prefixes/segment matches, then substring matches. Fuzzy subsequence fallback is used only if there are no direct matches, as demonstrated in the preview. Tie-break by match class, favorite status, saved order or recent visit sequence, then stable ID. Never use usage ranking to reorder the empty favorites list.

Deduplicate combined folder results by typed logical target identity, not lowercased text or filesystem canonicalization; retain source badges and relevant existing-tab IDs. The Open tabs filter retains distinct tab records and makes switching explicit. An ordinary favorite still means open in the requested target, even if another tab already shows it. Presentation highlights stay in the frontend; selection reconciles by ID and does not jump on background arrivals.

Alternative: ship frontend fuzzy filtering over a complete JSON array. Rejected under P1/P2 because it duplicates rules in desktop/TUI and cannot keep payloads bounded.

### 5. Path entry and recents have explicit work limits

Recognize platform-appropriate absolute paths, `~/`, `./`, `../`, Windows drive/UNC paths and supported remote addresses through shared parsing. Relative paths use the captured folder route; reject relative input when it has no filesystem base. Ordinary search text is never executed or silently interpreted as a relative path. Password-bearing addresses are rejected by the shared connection validator.

Local completion lists only the explicitly typed parent, asynchronously, with bounded result windows and cancellable generations. Stream provider entries through bounded matching state rather than materializing the entire directory in the frontend; surface incomplete completion coverage and allow continued explicit path entry. Cap concurrent completion work per workspace, cancel superseded requests and never run provider calls while holding the workspace lock. Remote typing uses cached known targets only; explicit Open enters the existing connection workflow.

Recent folders record one successful visit per accepted navigation generation, including an empty successfully listed folder. Failed/cancelled attempts, picker highlights, enumeration batches, and passive tab activation do not create visits. The list is session-only, bounded to 200 unique typed targets, with recent visit sequence ordering; Clear recent does not clear per-tab Back/Forward. Structured `navigation.record_recent_folders` defaults true; disabling clears this list and stops recording until reenabled. Ship the setting/example and expose it through existing settings surfaces.

### 6. Navigation carries captured intent across async work

Resolve an invocation context once: invoking pane/tab, its route generation, opposite pane's active tab/generation and focus return target. Pass the desired destination mode explicitly. `hotlist.go` resolves a saved record into the shared open-folder path; direct paths and search results use the same path. Existing-tab switching uses an exact tab ID; it does not open a duplicate.

Modes are current tab, new tab in invoking pane, other captured tab, new tab in other pane, and explicit switch-existing-tab. Other-pane modes retain invoking-pane focus and selection; ordinary modes focus their destination. Current-destination equality is a no-op preserving cursor, selection and history. Local validation failure preserves the original tab; successful navigation uses existing history/selection rules. A requested new local tab is created only after validation; failed validation must not leave an empty tab.

Async connection/completion replies carry attempt/query IDs and capture generations. Closed/moved tabs or user navigation during a pending attempt invalidate the action; never retarget it to a new active tab. Repeated activation coalesces into one intent. Remote acceptance can transition to the existing loading/unavailable pane without blocking for metadata; listing success and connection acceptance remain distinct. Cancellation removes navigation interest, while late OS mount completion follows existing network semantics.

Resolution is separable from navigation: a **pick-only** mode resolves any search result, favorite or explicit path into the same typed destination and returns it without touching a pane, tab, selection, history or connection. Destination forms (copy/move, favorites-as-destinations F1) consume it; this change only exposes and tests it.

Remote favorites resolve their saved connection ID and provider-relative subfolder only on explicit activation. Reuse sign-in/trust/recovery; credentials are never stored in a favorite. Connection rename preserves references; forgotten connections leave repair choices. Saving an unsaved remote first completes shared Save connection, then saves the favorite; report separate outcomes if connection saving succeeds but favorite persistence fails. Retry saving must not duplicate the connection.

### 7. Preserve commands while making the changed contract explicit

Retain `hotlist.add` and `hotlist.go`; extend their schemas with explicit targets and stable ID addressing. An omitted destination retains CLI active-tab semantics. Legacy `name` lookup succeeds only when unambiguous; specifying conflicting ID/name arguments is rejected. Ctrl+D remains bound to `hotlist.go` without a destination record and is routed into the picker by the shell.

Add discoverable management/reorder/group/Undo and recent-clear commands, plus shared folder-open and completion observation. Exact new IDs are frozen with the catalog/schema task before wiring, following existing conventions. Picker-specific actions and optional assigned Alt+1…9 derive from shared binding metadata; they do not reserve those chords globally. Test native Ctrl+Enter/Alt+Enter compatibility and always retain visible destination actions.

Extend `Query::Hotlist` to a paged typed result with stable IDs/targets and revision, and add combined folder search/completion observations. This intentionally changes wire shape; bump/document API compatibility through the repository's current versioning mechanism and update schemas, generated TS, snapshots, CLI grammar and exhaustive TUI matches together. Do not silently keep using an unbounded legacy list in the new desktop.

### 8. Desktop has one picker and a separate editor

Implement the flows in `design/workspace-refresh/FAVORITES.md`: Favorites toolbar button, star-and-chevron per pane, Locations cross-link, context-menu Add, command discovery, search-first dialog, All/Favorites/Recent/Open tabs, fixed footer and Open menu. An entrance always opens the picker; saved state never turns it into an implicit toggle. Context actions name their actual folder, and virtual routes expose typed unavailability.

Use an anchored dialog below the invoking pane with viewport clamping/centered fallback, restrained backdrop, search combobox/listbox semantics, full-path inspection/copy, live source/target labels and bounded scrolling. Keep the existing workspace style, scale/density themes and icons. Preserve IME/text editing, native key binding overrides, focus restoration and nested Escape. Outside click closes without activating a background file. Match selection by ID; stale result removal requires a new deliberate selection before Enter can redirect elsewhere.

The editor uses explicit Save/Cancel and dirty-draft protection when switching entries or closing. Include group/alias/quick-key conflicts, reorder by keyboard and pointer, removal/Undo and persistence feedback. Query and fields survive recoverable errors. Empty store and failed store load are distinct. Capture real Daylight/Night, narrow/split/enlarged states; user review of the HTML prototype is not pixel acceptance of the implementation.

## Risks / Trade-offs

- Store/API migration breaks old consumers → coordinated versions, fresh-process CLI/desktop tests, preserved backup and explicit downgrade instructions.
- Remote lifecycle crosses tabs and prompts → captured intent/generations, stable connection IDs and the existing shared coordinator.
- Storage locking or completion can block browsing → off-lock work, cancellation, bounded pending requests and typed busy/incomplete states.
- Many favorites or Unicode paths stress matching → limits, stable target values, windowed results and algorithmic counters; no normalization by probing disk.
- Recent history changes retention → session-only documented default, clear/disable and no session persistence.
- New toolbar entry alters approved composition → isolate this requested addition, preserve surrounding controls and obtain visual acceptance for the new surface.

## Migration Plan

1. Finish and sync 8a and its network predecessors; reconcile current schemas/ADRs. Add regression tests for v1 collisions and representative stored routes before changing behavior.
2. Implement v2 transaction/migration and typed API compatibility together with CLI/TUI readers. Preserve v1 data/backup and actionable failed migration. Rollback to old binaries requires explicit restoration of the backup, with loss of subsequent edits disclosed; never automatically downgrade.
3. Deliver shared query/navigation and desktop integration, then run fresh-process persistence, local/remote product loops and visual acceptance. Keep TUI's full presentation tasks in order 9.
4. Update guides, examples, specs, plan links and acceptance evidence. Commit implementation, archive only when all tasks pass, then use archive-to-adr to amend the identity/store/navigation decisions.

## Open Questions

No additional product-scope answer is needed to prepare implementation. Confirm the exact existing file-lock primitive and API version mechanism during foundation work before choosing an implementation; any new dependency must follow tech-stack/ADR policy. New picker modifier defaults and final visual captures require native conflict/accessibility verification, not assumptions from the browser study. If the existing CLI/native harness cannot drive a required seam, report the concrete infrastructure gap before building new infrastructure.

## Verification

Regression fixtures cover v1 migration, duplicate labels/targets, alias/slot conflicts, concurrent/stale writes, failed replace/backup, Unicode and unsupported legacy routes. Core tests assert whole-collection matching, stable paging, visit accounting, zero provider calls for warm search, bounded completion and all captured-target races. CLI proves persisted records and actual destination listing/state, including source selection and restart/reconnect with a changed mount identity. Native desktop proves keyboard/mouse entrances, editor/recovery, theme/geometry/focus and truthful outcomes. Proposed warm p95 goals remain 100 ms to open and 50 ms to update search with 1,000 favorites on reference hardware; measure separately from regression tests and do not relax existing P1 gates.
