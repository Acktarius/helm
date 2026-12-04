## 1. Decision record and stack

- [x] 1.1 Write the ADR "Use OS name indexers as an optional Find source; Helm keeps no index of its own" (next free number). Cover D1–D4, D8 and D9, the per-OS backend choices, the decision not to ship the Everything DLL or `es.exe`, and the licence review of re-implementing the Everything IPC protocol (open question 5). Update `docs/adr/README.md`. Verify: the ADR is linked from the README, and `docs/decisions.md` rules are followed.
- [x] 1.2 Update the `helm-platform` row in `docs/tech-stack.md`: name-index port; the `Win32_System_DataExchange` feature on the existing `windows` 0.61 crate; `mdfind`/`mdutil`/`plocate`/`mlocate` called by absolute path; no new crate. Verify: `Cargo.lock` gains no new package when the change lands (`git diff Cargo.lock` lists no added `[[package]]`).

## 2. Platform port and native backends (`helm-platform`)

- [x] 2.1 Add `name_index` with the `NameIndex` port, probe, coverage, freshness, omission, reason and error types, batch and limit constants, the shared reference matchers for each backend's syntax, and per-backend translation that matches the same paths or more (or is ineligible). Verify: proptest that translation never narrows the Find matcher, via `cargo test -p helm-platform`.
- [x] 2.2 Linux backend: tool discovery in fixed directories (plocate, then mlocate), database age, `updatedb.conf` `PRUNE*` parsing for omissions and coverage, NUL-separated streaming with the limit, and kill/reap on cancel. Verify: unit tests on recorded output and config fixtures, plus a test that the child is reaped on cancel.
- [x] 2.3 macOS backend: `/usr/bin/mdfind -0 -onlyin` query, `mdutil -s` coverage parsing, the hidden-file omission note, the limit, and kill/reap. Verify: parser unit tests on recorded fixtures. Runtime is compile-only unless a macOS host is available, and the evidence says so.
- [x] 2.4 Windows backend: Everything 1.4 IPC query/reply over `WM_COPYDATA` with a message-only reply window on the query thread, database-loaded and NTFS-drive-indexed requests, `max_results = limit + 1`, and typed `not_running`/`ipc_refused`/`unsupported_version` reasons. Verify: reply decoding unit tests on recorded byte fixtures, and a manual smoke test against a running Everything recorded in evidence.
- [x] 2.5 `NativeNameIndex` selection per OS. Verify: `cargo clippy -p helm-platform --all-targets -- -D warnings` on the host OS, and no `#[cfg(target_os)]` outside `helm-platform` (`rg 'cfg\(target_os' crates apps --glob '!crates/helm-platform/**'` unchanged).

## 3. Fake index (`helm-testkit`)

- [x] 3.1 `FakeNameIndex`: scripted availability, coverage, freshness, omissions, candidates, batch delay, timeout, mid-stream failure and call counters; a builder from a `FakeVfs` tree using the reference matchers; and a JSON fixture loader for `helm-cli`. Verify: `cargo test -p helm-testkit`, including the stale-after-mutation test.

## 4. Core find integration and setting (`helm-core`)

- [x] 4.1 Add the `find.use_system_index` setting (`off`|`auto`, default `off`), its validation, the checked example and typed query/update. Verify: legacy-load, round-trip and refused-`require` tests via `cargo test -p helm-core`.
- [x] 4.2 Inject the port into the workspace. Implement `index` resolution, per-root eligibility and fallback reasons, the `require` pre-start error that leaves the prior session intact, and `Query::FindIndexStatus` with the 30 s cache. Verify: `FakeNameIndex` tests for each fallback reason, the mixed local and remote roots case, the `require` error, and cache call counts.
- [x] 4.3 Index source in `FindEngine`: per-alternative queries with path de-duplication, candidate checking (root containment, matcher, depth, exclusions, `metadata_no_follow` with the 4,096-directory ancestor cache, link ancestors, hidden handling, kind/size/date), stale-entry counting, batch appends, the limit, cancel/stop, fallback only before the first candidate, overlap de-duplication with walked roots, and scanned/current-root progress. Verify: the walk-equivalence property test on an unchanged tree, deleted-file, link-ancestor, limit, cancel and mid-stream-failure tests, and an existing find test run showing `off` unchanged.
- [x] 4.4 P1 guard: a call-counting fake shows zero index calls during listing, refresh, navigation, quick filter, quick search, Go to queries, suggestions and settings reads. Verify: dedicated test in `cargo test -p helm-core`.

## 5. API (`helm-api`)

- [x] 5.1 Add `FindIndexMode`, `FindSource`, fallback reasons, the complete-from-index outcome, `Query::FindIndexStatus` and `IndexUnavailable`, with serde defaults for older payloads. Bump the schema snapshot deliberately, with a version narrative. Verify: `cargo test -p helm-api` and `cargo insta review` accepted only for the intended shapes.

## 6. Headless CLI and e2e (`helm-cli`)

- [ ] 6.1 Add `find --index off|auto|require`, `find index-status --json`, per-root source in the summary and JSON, and `--name-index-fixture` (dev-fixtures). Verify: CLI unit tests and output snapshots.
- [ ] 6.2 Add `--json` and `--dry-run` to `helm-cli settings show/set` for every key, unless another change has already landed them (D10), and cover `find.use_system_index`. Verify: CLI tests for dry run without writing, JSON shape and refused values.
- [ ] 6.3 Product-loop e2e through the real binary with a fixture tree and name-index fixture. It covers an index-answered search with a stale entry dropped, `auto` falling back with `backend_unavailable`, a `require` failure keeping the prior session, feed-to-listbox of index hits, and `index-status --json`. Verify: `cargo test -p helm-cli --test <find e2e target>` (non-soak). Record the e2e outcome in the change.

## 7. Desktop (`apps/helm-desktop`)

- [ ] 7.1 Regenerate API types. Add the Search method control with availability and fix text, the inline `IndexUnavailable` error, and footer and fed-pane chrome source/freshness/omission/fallback labels. Add Search folders instead, and the Settings entry (label, explanation, availability, reset, search synonyms). Verify: Vitest for mapping, labels and the re-run dispatch, plus `vite build`.
- [ ] 7.2 Runtime check through the existing native harness: method control, unavailable state, index-labelled results (with a fixture-backed or real index), Search folders instead, and keyboard focus in Daylight/Night. Verify: harness evidence recorded; a mockup does not count.

## 8. TUI (`apps/helm-tui`)

- [ ] 8.1 Add the Search method field with availability, status-line source/freshness/fallback/stale count, the re-run-as-folders action, the `IndexUnavailable` rejection handling and the Settings screen entry. Verify: `cargo test -p helm-tui` with `FakeNameIndex`-backed core tests.

## 9. Documentation

- [ ] 9.1 Update `docs/user-guide.md` (what the system index is, per-OS requirements, freshness and omissions, Search folders instead, `require` for scripts), `docs/tc-migration.md` (Everything-based name search versus Helm's opt-in method), `docs/agent-settings-guide.md` (`find.use_system_index` with dry-run usage) and `docs/roadmap.md` §8 status. Note in the user guide that Go to does not search the index (D8). Verify: links resolve, and the docs name only behavior that the tests prove.

## 10. Final verification

- [ ] 10.1 Run `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace --exclude helm-cli`, then `cargo test -p helm-cli --lib` plus the affected non-soak CLI targets. Use the AGENTS.md job and thread limits. Record which native backends were runtime-tested and which are compile-only. Verify: all green, and the evidence lists the per-OS runtime coverage honestly.
