# Tasks

## 1. Core: find-results pane mode

- [x] 1.1 Per-tab find-results overlay (`Tab::find_view`); `apply_navigation`
      is the single exit choke point; underlying listing stays alive
- [x] 1.2 `Query::ListWindow`/`PaneChrome`/`Workspace` serve find hits +
      `listing_kind` + `find_results` summary for fed tabs
- [x] 1.3 Cursor moves, `cursor.to`, `chosen_paths`/`cursor_path`,
      `nav.enter` (dir → descend, file → jump) resolve against the hit table
- [x] 1.4 `select.*` / sort / quick-filter no-op over the overlay; fed tab
      persists as its real directory
- [x] 1.5 `find.feed_to_listbox` redefined (NoFindSession without a session,
      else feed the active tab); old select-same-dir behavior removed
- [x] 1.6 Engine `current_dir` + `FindResult.current_dir`; schema snapshot
      updated; TUI/CLI feed e2e updated

## 2. Frontend

- [x] 2.1 Pane-header "Find results" badge (accent chip + query summary) from
      `PaneChromeSnapshot`
- [x] 2.2 Hit rows: root-relative parent path + matched-text highlight
      (substring patterns)
- [x] 2.3 Footer shows current walk directory while searching
- [x] 2.4 Content-search discoverability (hint + placeholder)
- [x] 2.5 Fix NoArgs dispatches (`find.stop`/`find.cancel`/`find.feed_to_listbox`
      must omit `args` — `{}` fails registry validation; found via e2e)
- [x] 2.6 e2e evidence: dialog polish + fed-pane badge verified in the real
      webview; find-form-jump / find-failed-root still green

## 3. Docs

- [x] 3.1 This change's spec deltas (find-files, desktop-find,
      selection-model, helm-tui)
- [x] 3.2 ADR-0074 for the pane-overlay design; archive on green
