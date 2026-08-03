## 1. Core UI entry-point noops

- [x] 1.1 Wire `palette.open` and `nav.history_list` as successful no-op handlers in the workspace registry
- [x] 1.2 Update tests that asserted permanent `CommandNotWired` for those two ids; keep `panel.drive_menu` unwired
- [x] 1.3 Prove via `helm-cli workspace` / unit tests that dispatch succeeds with no path/hotlist/history mutation

## 2. Tab history query (API)

- [ ] 2.1 Add bounded `Query::TabHistory` (or equivalent) returning back/forward `VPathRepr` lists; `NoWorkspace` when closed
- [ ] 2.2 Snapshot-guard + regenerate desktop frontend types
- [ ] 2.3 Expose via `helm-cli workspace` query path; unit/CLI tests for stacks after navigations

## 3. Desktop overlay chrome

- [ ] 3.1 Shared dialog helper / conventions (showModal, Esc, focus restore, chord-suppress flag)
- [ ] 3.2 Implement `PaletteOverlay` over `Query::Commands` with fuzzy filter and execute-on-confirm
- [ ] 3.3 Implement `HotlistOverlay` over `Query::Hotlist` with Add current (`hotlist.add`) and go (`hotlist.go`)
- [ ] 3.4 Implement `HistoryOverlay` over tab history query with navigate-on-confirm
- [ ] 3.5 Wire `main.tsx`: open palette/history on successful execute ids; route `hotlist.go` needsName to hotlist picker; suppress chords while any overlay open
- [ ] 3.6 Frontend unit tests for each overlay (open/filter/pick/dismiss)

## 4. Product loop / autorun

- [ ] 4.1 Add overlays autorun scenario (palette open→execute with domain side effect; optionally hotlist add→go)
- [ ] 4.2 Author `e2e.json` steps + green `forge e2e run`; update `spine.json` rows with evidence paths
- [ ] 4.3 Update `docs/running-helm.md` for palette/hotlist/history desktop behavior (retire “Not wired” for those)
