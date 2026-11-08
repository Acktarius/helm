## 1. Reconcile foundations and freeze contracts

- [x] 1.1 Confirm `workspace-favorites-navigation` (8b) and `workspace-tui-redesign` (order 9) are completed and synced; reconcile their final folder query, source/filter enum, dedupe identity, activation modes, pick-only result, `navigation` settings section and picker/TUI components against design.md; record any drift in design.md before coding. Verify: a short reconciliation note in the change and `openspec validate project-places --strict` still passing.
- [x] 1.2 Add failing regressions first: a FakeVfs workspace inside a fixture project shows no project results, a `../` target is not rejected by any validator, and the local provider's `read` follows a final symlink. Verify: the new tests fail for the stated reason before any implementation.
- [x] 1.3 Freeze the `places.toml` v1 schema and limits, command IDs (`hotlist.project_reload`, `hotlist.project_show_file`, `hotlist.project_add_favorite`), `Query::ProjectPlaces`/`Event::ProjectPlacesChanged`, Project source/provenance and error kinds; confirm no new dependency per docs/tech-stack.md. Verify: catalog and API schema snapshots updated in one reviewed commit.
- [x] 1.4 Inventory the CLI, native desktop and TUI PTY harness seams needed below (fixture projects, symlink/junction/FIFO creation per platform, provider call counters) and report any new-infrastructure need before building it. Verify: inventory recorded under `design/workspace-refresh/evidence/project-places/`.

## 2. Provider and test-kit support

- [x] 2.1 Add optional strict `metadata_no_follow` and bounded no-follow regular-file read (default unsupported), and implement them in LocalProvider. Strict metadata must skip ordinary metadata's following target-kind enrichment. The read uses `O_NOFOLLOW|O_NONBLOCK` + `fstat` regular on Unix; open-reparse-point + handle type check on Windows. Verify: no target resolver/fallback in strict probes, existing enriched metadata preserved, final symlink, Windows junction and directory symlink, Unix FIFO (returns promptly), directory, and a 1 MiB file cut at limit + 1.
- [x] 2.2 Add a FakeVfs link node, strict metadata and bounded read with separate per-operation call counting. Verify: helm-testkit tests for link metadata, strict no-follow probes, refused bounded read and independent counters.

## 3. Core: schema, validation and confinement

- [x] 3.1 Implement the strict v1 parser/validator: required version, 64 KiB cap, 100 places, 16 groups, label/group byte limits and forbidden characters, unknown-key rejection, duplicate targets, all-or-nothing result with ≤ 16 diagnostics of ≤ 256 bytes. Verify: table-driven tests for every rule plus hostile fixtures (deep nesting, huge strings, invalid UTF-8, `command` field).
- [x] 3.2 Implement target validation identical on all platforms (leading `/`, `\`, `:`, empty/`.`/`..` segments, leading `~ @ $ %`, `<>"|?*`, controls, trailing space/dot, reserved device names, 32 segments/1,024 bytes/255-byte segments, whole-target `.`) and segment-wise append to the logical root. Verify: unit tests for each rejection and a property test that no accepted target yields a `VPath` outside the root.

## 4. Core: discovery, cache and status

- [x] 4.1 Implement the ancestor walk (≤ 32 folders, excluding filesystem and drive roots, `.helm` then `places.toml` non-following probes, nearest wins, invalid nearest file does not fall back, `.helm` without file continues) and Local/System-only gating via provider identity. Verify: FakeVfs tests asserting found root, ≤ 64 metadata calls at depth 40, zero calls for SFTP/archive/virtual/network-classified routes, and linked `.helm`/`places.toml` reported invalid.
- [x] 4.2 Run discovery on active-folder change (successful navigation generation, tab switch, session restore) on ≤ 2 workers off the workspace lock with per-pane generations, supersession and a 2 s deadline. Verify: hang-fault tests showing unavailable status after the deadline, listing progress unaffected, no third worker, and discarded late results.
- [x] 4.3 Implement the session cache (512 folder records, 16 parsed files, LRU, 30 s revalidation on folder change only, metadata fingerprint re-read rule) and invalidation by watch events on `.helm`/`places.toml`, reload and setting change; emit one status event per status/revision change. Verify: counter tests for cache hit (zero calls), revalidation without re-read, re-read on fingerprint change, watch-driven invalidation and no persistence across workspace reopen.
- [x] 4.4 Add `navigation.project_places` (default true) to settings with round trip, example documentation and disabled/re-enabled behavior. Verify: settings tests for legacy default and round trip; workspace tests showing zero discovery calls while disabled and pending→active after re-enabling.

## 5. Core: folder query, activation and commands

- [x] 5.1 Add Project source results to 8b's folder query from the cache only: stable identity from root + target, label/group/target/root-name matching, All ordering (favorites, project file order, ≤ 5 recents), Project filter, per-pane status. Verify: query tests with 1,000 favorites + 100 places, zero provider calls, two panes with different projects, pending-then-active without identity change.
- [x] 5.2 Implement ranking (match class, Favorite > Project > Recent > Open tab, order, identity) and dedupe/merge with favorites and recents by typed logical target without canonicalization. Verify: tests for favorite+project merge (favorite identity, Project badge), project+recent merge, exact project over fuzzy favorite, case-distinct targets.
- [x] 5.3 Implement activation pre-step (re-resolve against current cache → `ProjectPlaceStale`; non-following component walk ≤ 32 calls → `ProjectPlaceLinkRefused`; missing → existing missing-folder error) for every destination mode, plus pick-only provenance with zero calls and the separate verification call. Verify: tests for each mode preserving source selection/focus, link at each depth, root reached through a link accepted, stale entry, pick-only counters.
- [x] 5.4 Register `hotlist.project_reload`, `hotlist.project_show_file`, `hotlist.project_add_favorite` with availability (disabled, not applicable, no project, invalid keeps show-file, no favorites store, stale), no default bindings, palette keywords. Verify: catalog snapshot, availability tests, add-to-favorites persisting through 8b's store (existing target revealed unchanged) and no write to the project folder (FakeVfs write counters zero).

## 6. API and helm-cli product loop

- [x] 6.1 Expose `Query::ProjectPlaces`, `Event::ProjectPlacesChanged`, Project source/provenance and new error kinds; document the additive change in the API version narrative. Verify: `cargo test -p helm-api` insta snapshots, `NoWorkspace` test, generated desktop TS regenerated and checked.
- [x] 6.2 Add `helm-cli project-places list <path> [--json]` and `check <file> [--json]` with the specified exit codes. Verify: CLI tests against a temp fixture project for nested-folder listing, invalid file (exit 0 for list, non-zero for check), unresolvable path error, and JSON records.
- [x] 6.3 Add workspace `query project-places <left|right>` and drive `exec hotlist.project_*` plus project activation through the workspace script. Verify: product loop asserting the right pane's `query window` listing after opening a place, unchanged left path/selection, favorites file contents after add-to-favorites, reload picking up an edited file, and disabled setting yielding status disabled.

## 7. Desktop

- [x] 7.1 Render the Project section in the Favorites picker: root-name header with root path details, rows with label/relative target/group/Project badge and accessible names, Project filter chip only for active/invalid projects, quiet pending line, invalid warning row with diagnostics disclosure and Show places file. Verify: frontend unit/component tests and `npm` type/lint checks.
- [x] 7.2 Wire row actions (Open modes, Copy path, Add to favorites) and inline link-refused/missing/stale errors that keep the query; re-query on `ProjectPlacesChanged` without moving the selected identity. Verify: component tests for late status updates and error placement.
- [x] 7.3 Add the Config UI toggle for `navigation.project_places` beside the navigation settings with sidebar keywords project/places/.helm/favorites and failed-write handling. Verify: Config UI tests for immediate effect and restart persistence.
- [x] 7.4 If `favorites-quick-access` (F2) has shipped, add a separate Project section to its quick menu from the same query; otherwise record the hand-off in this change's evidence README. Verify: quick-menu component test or the recorded hand-off.
- [x] 7.5 Extend native acceptance with a fixture project: discovery after navigation, search, each Open mode, Add to favorites, invalid-file warning, link refusal and disabled setting, asserting listings, selection and favorites store; capture Daylight/Night at 1280×800 and 1024×768 for visual acceptance. Verify: native harness run recorded with platform coverage.

## 8. TUI

- [x] 8.1 Render the Project section in order 9's terminal picker from the same queries (header, marker, relative target, group, one status line for pending/invalid/disabled, diagnostics view, show-file) and wire activation/add-to-favorites through shared commands. Verify: cell/style snapshot tests and exhaustive match updates compile.
- [x] 8.2 Extend the PTY product loop: open picker inside a fixture project, filter Project, activate a place, add one to favorites, and view an invalid project's diagnostics. Verify: PTY assertions on pane listing and favorites store contents.

## 9. Docs and examples

- [x] 9.1 Ship a checked `places.toml.example` (schema, limits, rejected forms, nearest-wins, link rule) next to the loader, document `navigation.project_places` in `settings.toml.example`, and add a parse test that loads the example. Verify: example test passes.
- [x] 9.2 Update `docs/user-guide.md` (Project section, authoring, sharing via git, safety rules, disabling), `docs/running-helm.md` (CLI list/check and workspace query), `docs/tc-migration.md` (difference from TC hotlist commands), Keyboard Help/palette wording and AGENT-INDEX links. Verify: docs reviewed against the specs; link check passes.

## 10. Verify, measure and finish

- [ ] 10.1 Run scoped tests (`cargo test -p helm-vfs -p helm-testkit -p helm-core -p helm-api`, `cargo test -p helm-cli --lib` plus affected non-soak CLI targets, `helm-tui` tests), scoped Clippy with `-D warnings`, `cargo fmt --check`, and desktop frontend checks; account for pre-existing failures separately. Verify: command outputs recorded in the evidence folder.
- [ ] 10.2 Measure on recorded reference hardware: cold discovery at depth 32 (goal p95 ≤ 10 ms on local SSD) and warm picker/search with 1,000 favorites and 100 project places against 8b's 100/50 ms warm p95 goals; confirm zero provider calls on warm search. Verify: results and hardware under `design/workspace-refresh/evidence/project-places/` without changing P1 gates.
- [ ] 10.3 Record headless, native and PTY e2e evidence and platform limits (junction/FIFO coverage per OS) under `design/workspace-refresh/evidence/project-places/`, run a review pass and fix findings, then commit the implementation. Verify: evidence README lists each acceptance seam with its outcome.
- [ ] 10.4 Sync specs and archive the change after all tasks pass, run the archive-to-adr judgment (expected ADR: untrusted project-local configuration, confinement, link refusal and nearest-wins) and commit the archive. Verify: `openspec validate --strict` before archive and the archived proposal carries its Decision record or `No ADR` stamp.
