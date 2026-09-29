## Context

See proposal.md for motivation. Today favorites are a flat name→`VPath` list (`crates/helm-core/src/workspace/hotlist.rs`) persisted by `HotlistStore` (`hotlist_store.rs`, v1 TOML, `deny_unknown_fields`, sibling-temp rename). `workspace-favorites-navigation` (8b) replaces that with stable IDs, a v2 store, a core folder query over favorites, session recents and open tabs (paged, no I/O), explicit activation modes, pick-only resolution (8b task 5.6) and a `navigation` settings section (`navigation.record_recent_folders`). Order 9 builds the terminal picker on the same query. This change starts only after both are completed and synced; every `folder-navigation` and favorites requirement here is **ADDED** because 8b's requirements are not in `openspec/specs/` yet, and they build on 8b's contracts without restating them.

Relevant facts in the code:

- `VPath` (`helm-vfs/src/vpath.rs`) is a logical segment list; `VPath::parse` splits on `/` and does not interpret `.`/`..`, so containment must be enforced before a target becomes a `VPath`. Windows drives are the first segment (`/C/...`).
- `LocalProvider::metadata` uses `symlink_metadata` and reports `FileType::Symlink { target }`; Rust reports Windows junctions (name-surrogate reparse points) as symlinks. `LocalProvider::read` uses `File::open`, which follows links and blocks on a FIFO until a writer appears — unsuitable for untrusted discovery.
- `provider_identity` (`helm-core/src/provider_identity.rs`) classifies a path from the provider kind plus cached Locations into Local/System/Network/Sftp/Archive/Virtual with no I/O.
- `LocalProvider::watch` is per-directory and non-recursive; panes already watch their listed folder.
- FakeVfs (`helm-testkit`) has fault rules that count calls per operation kind, but no link node yet.
- Settings (`settings.rs`) are typed sections; readers ignore unknown keys (as `ui.fn_bar_hidden` did).
- Command IDs are `namespace.action` (`hotlist.add`, `hotlist.go`) in `command/catalog.rs`; favorites stay in the `hotlist` namespace and Hotlist category (Decision 1).

## Goals / Non-Goals

**Goals:** shared per-folder navigation shortcuts; zero I/O on picker/search; bounded, cancellable local discovery; untrusted input that cannot run anything or leave its root; predictable nearest-project rule; one core implementation consumed by CLI, desktop and TUI.

**Non-Goals:** writing project files; merging nested projects; remote/archive/network discovery; target expansion (F4 aliases, F6 templates); project keymaps, quick keys or view presets (F2/F3 stay personal); trust prompts; a global index of projects.

## Decisions

### 1. File and schema: `.helm/places.toml`, version 1, all-or-nothing

```toml
version = 1

[[place]]
label = "Docs"
target = "docs"

[[place]]
label = "Release build"
target = "target/release"
group = "Build"
```

`version` is required (a new format has no legacy to default). Limits: 64 KiB file, 100 places, 16 distinct groups, label 1–128 bytes, group 1–64 bytes, target ≤ 1,024 bytes and ≤ 32 segments of ≤ 255 bytes. Labels/groups reject C0/C1 controls, DEL and bidi formatting characters (U+061C, U+200E–U+200F, U+202A–U+202E, U+2066–U+2069). No project `name` field: the section header uses the root folder's own name, so a file cannot present itself as "Home" or another project. Duplicate targets are rejected; duplicate labels are allowed (rows show targets). Any violation invalidates the whole file with ≤ 16 diagnostics of ≤ 256 bytes (index, field, line from the TOML span where available, bounded excerpt).

Rationale: all-or-nothing makes a shared file behave identically for every teammate and makes errors visible instead of silently dropping entries. Alternative: accept valid entries and skip bad ones — rejected because two teammates would see different lists with no visible cause, and "strict" would become "lenient with warnings". Alternative: JSON or YAML — rejected; TOML matches `hotlist.toml`/`settings.toml` and reuses existing `toml`/`serde` (no new dependency).

### 2. Discovery on active-folder change, local only, bounded, asynchronous

Trigger: a pane's active folder changes through successful navigation (the same successful navigation generation 8b uses to record recents), tab switch or session restore. Skip without I/O unless the provider kind is Local and `provider_identity` classifies the folder Local or System (network-mapped drives, SFTP, archives and virtual routes report not applicable).

Walk: from the folder upward, at most 32 folders, never the filesystem root or a drive root (a `VPath` with fewer than one segment on Unix, fewer than two under a Windows drive segment). Per folder: non-following `metadata(<dir>/.helm)`; `NotFound` → next ancestor; a real directory → non-following `metadata(<dir>/.helm/places.toml)`; missing → next ancestor; present → stop. That is ≤ 64 metadata calls, then one bounded no-follow read (Decision 6). Work runs on a discovery worker (≤ 2 per workspace) off the workspace lock, carries the pane and a request generation, and has a 2 s deadline; a newer request for the same pane supersedes an older one, and a late result for a superseded generation is discarded. A worker stuck in a syscall occupies one of the two slots; when both are occupied, new requests coalesce to the newest per pane and report pending until a slot frees, never spawning more threads.

The folder query, `Query::ProjectPlaces` and picker opening read only the cache.

Rationale: P1 forbids I/O on the warm picker/search path, so discovery must finish before the picker needs it; folder changes are the natural point and are already asynchronous. Alternative: discover lazily on picker open — rejected (I/O on the warm path, visible latency). Alternative: recursive watches on every ancestor `.helm` — rejected (watch handle cost, non-recursive local watches, platform limits).

### 3. Nearest project wins; no merge

The nearest folder with `.helm/places.toml` is the pane's only project, even when that file is invalid or refused (diagnostics, zero entries, no fallback). A `.helm` directory without `places.toml` is not a project.

Rationale: this matches how developers already treat nested `.git` repositories and submodules; one root name per section, one file to diagnose, and a vendored package's file never mixes with the host project's. Alternative: merge ancestors (`.editorconfig` style) with one section per root — rejected for this change: multiple sections, cross-file ordering/dedupe and a larger untrusted surface, while authors of a nested project can list what they need inside their own root. Falling back past an invalid file was rejected because the list would change silently when a teammate breaks the inner file.

### 4. Confinement by rejecting escape syntax, validated identically on every platform

Targets are literal relative paths. Rather than normalizing and then checking a prefix, the validator rejects every construct that could leave or reinterpret the root: leading `/`, `\`, `:`, empty, `.` and `..` segments (only a whole-target `.` means the root), leading `~ @ $ %`, `<>"|?*`, controls, trailing space/dot and reserved device names. Accepted segments are appended to the logical root `VPath` one by one.

Rationale: lexical `..` normalization is unsound where links exist (`a/link/..` is a different folder physically than lexically), and authors never need `.` or `..` in a root-relative target, so rejecting is both simpler and safer. Platform-independent rules keep one file valid or invalid for everyone. Rejecting `~ @ $ %` prevents authors from assuming F4/F6 or shell expansion. Alternative: normalize then require the root prefix — rejected (unsound with links, platform-dependent separators and case rules).

### 5. Logical paths; links refused at activation by a non-following walk

The project root is the logical ancestor `VPath` of the pane's folder, never canonicalized, consistent with 8b's rule that logical routes are identities. Discovery refuses a linked `.helm` or `places.toml`. Activation re-resolves the result against the pane's current cached project, then checks each folder from the first target segment to the target with non-following `metadata` (≤ 32 calls, off lock): any `FileType::Symlink` (including junctions) or non-directory refuses with `ProjectPlaceLinkRefused { segment }`; `NotFound` maps to the existing missing-folder error; then 8b's activation proceeds. Components above the root are not checked — the user reached the root by their own navigation. Cloud-sync placeholders are not name-surrogate reparse points and remain ordinary folders.

Rationale: checking the components we are about to enter is exact, bounded and needs no new resolution API. Alternative: canonicalize the root and target and compare prefixes — rejected: no provider operation exists, Windows canonicalization of junctions or UNC reparse targets can contact a remote SMB host (credential exposure), 8.3/case aliasing complicates prefix checks, and it contradicts logical identity. Alternative: check links at discovery time — rejected: up to 100×32 calls per discovery, targets such as `target/release` may not exist yet, and the result is stale by activation time anyway.

### 6. Bounded no-follow regular-file read as an optional provider capability

Add an optional VFS read for small configuration files: open without following the final component (`O_NOFOLLOW | O_NONBLOCK`, then `fstat` must be `S_ISREG` on Unix; `FILE_FLAG_OPEN_REPARSE_POINT` with a handle file-type/attribute check on Windows), then read at most limit + 1 bytes. The default trait implementation reports unsupported; LocalProvider and FakeVfs implement it (FakeVfs with call counting and a link node). Discovery uses only this read.

Rationale: the existing `read` follows links and can block forever on a FIFO; changing it would alter viewer/search semantics. Alternative: `std::fs` directly in core — rejected: bypasses the provider seam that tests and FakeVfs depend on.

### 7. Session cache with metadata fingerprints and explicit invalidation

Cache keyed by (mount/provider identity, folder `VPath`): per folder either "no project file here" or "project file here" with the parsed result and a fingerprint (object identity when available, size, mtime). Bounds: 512 folder records, 16 parsed files, LRU eviction, never persisted. A record older than 30 s is revalidated on the next active-folder change that uses it (metadata only; the file is re-read only if the fingerprint changed). Invalidation: existing pane watch events naming `.helm` or `places.toml`, `hotlist.project_reload`, and any change of `navigation.project_places`. Each change of a pane's status or project revision emits one event.

Rationale: most navigation stays inside one project, so cached ancestors cost zero calls; the 30 s window bounds staleness for edits made outside Helm without polling. Alternative: no cache — rejected (≤ 64 calls per navigation). Alternative: TTL only — rejected (edits inside Helm's own watched folders should appear immediately).

### 8. Query integration, ranking and dedupe

8b's folder query gains source `Project` and a per-pane project status. Result identity is an opaque value derived from the root and the target segments, so it survives reorderings of the file and reloads that keep the target. Empty All: favorites (saved order), project places (file order), then ≤ 5 unrepresented recents; the paging, 1,024-byte query limit and 50/200 windows from 8b apply to the combined list. Matching covers label, group, target segments and the root folder name. Ranking: match class, then source (Favorite > Project > Recent > Open tab), then saved/file/visit order, then identity — so an exact project label beats a fuzzy favorite, as 8b allows for recents. Dedupe uses 8b's typed logical target identity: favorite + project → the favorite result with a Project badge (the user's own record owns activation, quick key and label); project + recent → the project result with a Recent badge; Open tabs records stay distinct. A Project filter value is added to the query; frontends show its chip only while the pane's project is active or invalid.

Rationale: favorites stay first and never reorder (Decision 6 of FAVORITES.md); project entries are context, above transient recents. Alternative: project places before favorites — rejected, it would make the empty Ctrl+D view change position by folder. Alternative: separate project query without dedupe — rejected, the same folder would appear twice with different default actions.

### 9. Activation, pick-only and the F1 hand-off

Project results use 8b's shared activation and all destination modes. Pre-step: re-resolve by identity against the current cache (missing → `ProjectPlaceStale`), then the Decision 5 link check; failures leave all pane state unchanged. Pick-only returns the logical destination plus provenance `{ project_root, relative_target }` with no I/O (8b forbids probes in pick-only). Core exposes the same link check as a separate verification call; `favorites-as-destinations` (F1) decides whether project places are offered as copy/move destinations and, if so, must run it before filling the destination. This change does not modify copy-move or F1.

### 10. Helm never writes project files; authoring is edit + check

No command writes `.helm` or `places.toml`. Add to favorites (`hotlist.project_add_favorite`, argument: project place identity) resolves the target in core and calls 8b's Add with the absolute target and the project label; an existing same-target favorite is revealed unchanged. Show places file (`hotlist.project_show_file`) navigates the captured pane to `<root>/.helm` with the cursor on `places.toml`, from where the existing F4 editor applies. Authors validate with `helm-cli project-places check`.

Rationale: writing a shared, git-tracked file needs format-preserving edits, conflict handling with the author's editor and a review of what gets committed — a separate change if demand appears. Alternative: an explicit "Add to project places…" with preview — deferred for those reasons.

### 11. No trust prompt

A project file can only offer navigation to folders inside the folder the user is already browsing, cannot run anything, cannot leave its root, and every row shows its relative target. A per-folder trust store and prompt would add friction and persistent state without protecting anything further. The setting is the off switch.

### 12. Setting, commands, API and CLI

- Setting `navigation.project_places` (default `true`) in 8b's `[navigation]` section; documented in `settings.toml.example`; Config UI toggle beside `record_recent_folders`. Alternative: default off — rejected, the feature would be invisible and the data is repository-local and navigation-only.
- Commands (IDs proposed, frozen in task 1.3): `hotlist.project_reload`, `hotlist.project_show_file`, `hotlist.project_add_favorite`; Hotlist category, no default bindings, no chord reservation (P3).
- API (additive): `Query::ProjectPlaces { pane }` → status, root, file, revision, ≤ 100 entries, ≤ 16 diagnostics; `Event::ProjectPlacesChanged { pane, revision }`; folder-result source `Project` with provenance; errors `ProjectPlaceLinkRefused`, `ProjectPlaceStale`, `ProjectPlacesDisabled`, `ProjectPlacesUnsupportedRoute`. Schema snapshots and generated TS updated together.
- CLI: `helm-cli project-places list <path> [--json]` (fresh discovery, ignores cache and setting), `helm-cli project-places check <file> [--json]` (schema only, non-zero on invalid), workspace `query project-places <left|right>` and `exec hotlist.project_*`.

### 13. Frontends

Desktop: Project section in 8b's picker (header = root folder name, root path in details, rows with label, relative target, group, Project badge), quiet pending line, one warning row for invalid files, row actions Open modes / Copy path / Add to favorites, inline errors. `favorites-quick-access` (F2) consumes the same query and shows a separate Project section in its quick menu; whichever of F2/F8 lands second wires that section. TUI: same section in order 9's picker via the same queries; no terminal-side discovery.

## Risks / Trade-offs

- [Misleading labels in a hostile repository] → rows always show the project-relative target and root; no project name field; bidi/control characters rejected; entries stay inside the browsed root.
- [Shared writable directories (e.g. `/tmp/.helm/places.toml`) inject entries for other users' folders below] → entries remain confined to that directory and navigation-only; the section names its root; the setting disables the feature. An owner check is not available through the provider contract and is not added here.
- [TOCTOU: a component becomes a link between check and listing] → requires local write access to the project at that instant; the check still blocks committed links and junctions, which is the realistic vector (a repository cannot commit a race).
- [Hostile TOML (deep nesting, huge strings)] → 64 KiB cap before parsing, the parser's nesting limit, hostile fixtures and a fuzz/property test on the validator.
- [Stuck local disk] → 2 s deadline, ≤ 2 workers, pending/unavailable status; listing and operations unaffected.
- [Stale entries after external edits] → watch invalidation for visible folders, 30 s revalidation on navigation, explicit reload.
- [Nearest-wins hides monorepo root entries in sub-projects] → documented; sub-project authors add their own entries; merging stays a possible later change.
- [Junction detection relies on the platform's name-surrogate classification] → Windows junction and directory-symlink fixtures in the local-provider tests.
- [API growth for F1/F2 consumers] → additive source/status values; exhaustive TUI matches and snapshots updated in the same change.

## Migration Plan

1. After 8b and order 9 are completed and synced, reconcile the final folder-query, activation, pick-only, settings and picker contracts (task 1.1) and freeze IDs/wire names.
2. Ship additive API/settings; no store migration. Older builds ignore `navigation.project_places` and never read `.helm/places.toml`.
3. Rollback: disabling the setting stops all discovery; removing the feature needs no data cleanup (cache is in memory, Helm never writes project files).
4. Archive after all tasks pass; run archive-to-adr (likely an ADR: untrusted project-local configuration, confinement and nearest-wins).

## Open Questions

None blocking. Exact wire names are frozen in task 1.3 against 8b's final naming. The Config UI section that holds `navigation` settings is whatever 8b ships for `record_recent_folders`.

## Verification

Core tests (FakeVfs with call counters and link nodes, plus real-disk local-provider tests for symlinks, Windows junctions and Unix FIFOs): walk bounds (32 folders, ≤ 64 metadata calls), not-applicable routes with zero calls, nearest-wins and no fallback, every validator rule and limit with hostile fixtures, all-or-nothing diagnostics bounds, link refusal at every depth, root-through-link acceptance, cache hit/revalidate/re-read counts, invalidation paths, deadline and worker cap, disabled setting with zero calls, ranking/dedupe/merge with favorites and recents, stale activation, pick-only zero calls. CLI product loops assert listings, favorites store contents and counters. Desktop native harness and TUI PTY loops assert domain state. Measure on recorded reference hardware: cold discovery at depth 32 (goal p95 ≤ 10 ms on local SSD) and warm picker/search with 1,000 favorites plus 100 project places against 8b's 100/50 ms warm p95 goals; these are measured targets, not changes to P1 gates.
