## 1. Durable recent-folders store (helm-core)

- [x] 1.1 Add `crates/helm-core/src/recent_folders/store.rs`: v1 document (`version`, `instance`, `[[folder]] path/seq`), lossless `SuggestionPath` encoding, validation (size, unknown fields, ≤200, duplicates, local-only, unique seq), atomic write, damaged-file move-aside and newer-version detection; verify with unit tests for round-trip, each rejection, recovery and newer-version `cargo test -p helm-core recent_folders::store`.
- [x] 1.2 Add `recent_folders/writer.rs`: unsaved queue, pending forgets, locked save that reloads, applies the instance check (drop queue on missing/replaced file), merges by seq, keeps newest 200, writes, and returns the merged list; clear that deletes file + siblings with a typed `deleted | absent | failed{path,message}` outcome and a fresh instance afterwards; verify with tests using two writers on one temp dir (merge order, clear-not-undone, forget-not-restored, cap) `cargo test -p helm-core recent_folders::writer`.
- [x] 1.3 Wire the writer into the workspace: attach at open with injectable data dir/clock, seed `FolderVisits.recent` from the store before the first query, mark entries durable/session, queue only `VisitAdmission`-eligible promoted visits, rebuild the list after saves (design D2), background debounce/forced save and flush on drop; extend `clear_recent_folders`, `set_record_recent_folders` (re-read setting inside the save lock) and `forget_recent_folder`; return the clear outcome from `folders.recent_clear`; verify with FakeVfs workspace tests for restart order, ineligible-in-memory-only, disable deletes, forget survives restart, damaged store diagnostic `cargo test -p helm-core --lib workspace::` and `--test integration`.

## 2. Matching and saved-connection source (helm-core, helm-api)

- [x] 2.1 Replace the subsequence fallback with always-on loose classes 3 (word-start) and 4 (other) below direct classes; keep destination mode direct-only; verify with ranking tests for the spec scenarios (`hlm-reports` vs `Projects/helm`, `Projects/helm` vs `docs/schelm`, destination `prjhlm`) and the unchanged folder-suggestions gate reproduction test `cargo test -p helm-core` and `cargo test -p helm-cli --test integration suggestions`.
- [x] 2.2 Add saved-connection candidates for non-empty All navigation queries (nickname/host/share fields, saved-root target, source rank after open tabs, dedup with favorites/recents, excluded from filters, destination mode and quick menu) and the additive `FolderSearchRow.connection: Option<FolderConnectionObservation>`; update schema and API snapshots; verify with core tests asserting no provider calls or connection attempts and `cargo test -p helm-api` snapshot review.

## 3. Frontends and CLI

- [ ] 3.1 helm-cli: print the clear-recent outcome, flush recents on exit, and add product-loop integration tests: visit three local folders in one process, restart, folder query returns them newest-first; clear reports deletion and a new process sees none; saved connection found by nickname with zero connection attempts; verify `cargo test -p helm-cli --test integration recent_folders::`.
- [ ] 3.2 Desktop: connection label in the Favorites & folders picker, recent-folders switch description and clear/off outcome text, recent-folders store in Config diagnostics, settings-search keywords; regenerate API types; verify Vitest for picker, settings search and diagnostics, the contrast gate and `vite build`.
- [ ] 3.3 TUI: connection label in the Favorites & folders picker; verify `cargo test -p helm-tui` with a rendering test for a connection row.

## 4. Docs and product loop

- [ ] 4.1 Update `docs/user-guide.md` (recents kept across restarts, loose matching, servers in Go to), `docs/agent-settings-guide.md` and the settings example text for `navigation.record_recent_folders`, and `docs/roadmap.md` (R2 delivered, gaps closed); author `e2e.json` steps that drive the helm-cli loop and verify `forge e2e run` is green.
