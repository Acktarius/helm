## 1. Wire-API foundation (helm-api + dispatch + platform)

- [x] 1.1 Add `Query::View` / `Query::QuickView` (bounded window params) and `QueryResult::View` carrying session meta (path, resolved mode, encoding, file size) + mode-tagged payload (`Text(TextWindow) | Hex(HexWindow) | Image(ImageInfo)`); wire `handle_query` arms to the existing `Workspace` viewer/quick-view accessors; typed errors for no-session / quick-view-disabled; dispatch tests
- [x] 1.2 Add `Query::Find { offset, len }` → `QueryResult::Find` (existing `WindowResult` + is_complete, enumeration phase, hit count, find cursor); dispatch tests including mid-walk and failed-root states
- [x] 1.3 Add `Query::MultiRenamePreview` → rows (`PreviewRow`) + undo status (slot armed, apply job completed); dispatch tests covering unarmed / armed-incomplete / armed-complete
- [x] 1.4 Add `Query::Connections` → saved connections + per-connection connected flag + credential presence; dispatch tests with fake credential store and a connected fixture location
- [x] 1.5 Add `CredentialStore::has()` to helm-platform (real + fake stores) — existence without secret retrieval; unit tests
- [x] 1.6 Add `ApiErrorKind::HostKeyUntrusted { host, port }` and `HostKeyMismatch { host, port }`; map from `VfsError` variants through `CoreError`; tests proving neither collapses into generic `Vfs`
- [x] 1.7 Update the helm-api schema snapshot (ADR-0018) and regenerate frontend types; confirm bridge purity and handler-registration tests pass untouched
- [x] 1.8 CLI parity: switch scripted-workspace `query find` / `query view` / `query quick-view` directives and `helm-cli connections list` onto the new wire queries, preserving output contracts; existing CLI e2e scripts stay green

## 2. F3 viewer window

- [ ] 2.1 `overlays/viewer.ts` logic module: window paging state machine over `Query::View` (bounded requests, loading/error states, mode/goto handling); vitest coverage
- [ ] 2.2 `overlays/ViewerOverlay.tsx`: modal `<dialog class="shell-overlay">`, virtualized text/hex rendering, image preview with too-large state, session meta header, mode-switch + goto controls dispatching `view.set_mode` / `view.goto`
- [ ] 2.3 Wire open/close: `view.open` in `overlays/routing.ts`, open-signal in `main.tsx`, suppression entry, F3/Esc close via `view.close` with focus returned to the pane
- [ ] 2.4 Viewer autorun mode (`acceptance.rs` variant + token + reporter, `viewer-autorun.ts`, `main.tsx` runner) incl. the viewer-scroll measurement segment on a large fixture; success from fresh core re-queries
- [ ] 2.5 Playwright `viewer-*.spec.ts`: open on fixture text file, mode switch, close restores focus (listener-driven assertions only)

## 3. Ctrl+Q quick-view

- [ ] 3.1 `quickview.ts` logic + `QuickView.tsx` inactive-pane rendering (first window + meta, no chord suppression); re-query after executed commands / cursor moves; vitest coverage
- [ ] 3.2 Toggle wiring for `view.quick_toggle` (not a dialog — pane content swap) and restore-on-toggle-off
- [ ] 3.3 Extend viewer or overlays autorun to prove quick-view: enable, move cursor, verify synced content via fresh query, disable
- [ ] 3.4 Playwright quick-view spec: toggle on, cursor move updates preview, toggle off restores panel

## 4. Alt+F7 find panel

- [ ] 4.1 `find.ts` logic module: form state, poll loop (~250 ms while open, stop on complete), windowed results paging, phase/hit-count footer states; vitest coverage incl. failed-root
- [ ] 4.2 `FindOverlay.tsx`: query form (name/content/root prefilled), virtualized results list, honest progress footer; Enter → `find.jump` (+close+focus), feed-to-listbox action, Esc → `find.cancel`
- [ ] 4.3 Wire `find.start` in routing/suppression/main.tsx; reopen shows live session
- [ ] 4.4 Find autorun mode: start find on fixture tree, poll to completion, jump, verify cursor via fresh query; token + reporter
- [ ] 4.5 Playwright find specs: form → results → jump; failure state on bad root

## 5. Ctrl+M multi-rename dialog

- [ ] 5.1 `multirename.ts` logic: rule state → preview dispatch → `MultiRenamePreview` re-query, per-row status mapping, apply gating, undo availability; vitest coverage
- [ ] 5.2 `MultiRenameOverlay.tsx`: rule inputs, before→after rows with status styling (tokens only), Apply/Undo actions with honest disabled reasons, job progress via existing jobs surface
- [ ] 5.3 Wire `file.multi_rename.preview` in routing/suppression/main.tsx over current selection
- [ ] 5.4 Multi-rename autorun mode: preview → apply → job settle → verify renames via fresh listing query → undo → verify restore; token + reporter
- [ ] 5.5 Playwright multi-rename specs: live preview updates, collision blocks apply, apply+undo round-trip

## 6. Connection manager

- [ ] 6.1 `connections.ts` logic: `Query::Connections` list state, save/edit/delete flows, connect routing (keychain vs first-time password → parameterized connect with store-password), TOFU prompt state keyed off typed error kinds; vitest coverage incl. mismatch-never-acceptable
- [ ] 6.2 `ConnectionsOverlay.tsx`: list with connected/credential badges, form (no persisted password field), delete confirmation, TOFU prompt and mismatch refusal surfaces, disconnect action
- [ ] 6.3 Register `connections.manager_open` ui command (palette-reachable, no default chord); routing/suppression/main.tsx wiring; malformed-store surfacing via diagnostics pattern
- [ ] 6.4 Connections autorun mode (full loop, decided 2026-08-07): save → first-time connect with TOFU accept against a fresh known_hosts → verify connected + one remote listing query through the connected location → disconnect → delete, all verified via fresh queries; plus a host-key-mismatch refusal assertion (tampered known_hosts); token + reporter
- [ ] 6.5 Playwright connections specs: manager from palette, save/list/delete, TOFU prompt renders on untrusted key, mismatch shows refusal without accept
- [ ] 6.6 High-risk floor: independent per-task review of the connect/TOFU/credential paths (auth surface)

## 7. Relative perf gate, docs, and closure

- [ ] 7.1 Record `perf-baseline.json` as the median of 3 acceptance + viewer-scroll autorun runs on this VM, with host provenance fields; commit it
- [ ] 7.2 Comparator script — fails CI when p95 regresses beyond max(+25%, +2 ms absolute) per metric, with one automatic re-run before failing; failure names metric/baseline/observed/tolerance; wired into the existing autorun CI job; absolute `HELM_UI_TRUST_TIMING` gate untouched
- [ ] 7.3 Docs: update MVP-PLAN §5 checklist items (find/view/multi-rename checked only as far as a desktop user can perform them; connections item annotated), running-helm.md desktop sections, and this change's spec deltas archived per policy
- [ ] 7.4 Product-loop acceptance: green `forge e2e run` over the authored e2e.json loops (per-surface autorun binaries + CLI-parity script) — last task before verify
