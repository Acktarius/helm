## 1. Core: persisted maximized preference

- [x] 1.1 Add `viewer.maximized_f3` end-to-end following `viewer.wrap_f3`:
  helm-core settings schema/parse/serialize + workspace `update_settings`,
  additive `UpdateSettings` wire field in helm-api (+ deliberate schema
  snapshot regen), helm-cli settings field; tests: omitted defaults false,
  independent round-trip, rejected write leaves prior value

## 2. Frontend: redesigned viewer dialog

- [x] 2.1 New dialog chrome in `ViewerOverlay.tsx` + dedicated CSS:
  large default (min(110rem, 96vw) × 92vh), `--maximized` state
  (100vw/100vh, radius 0) toggled by a header button
  (`viewer-maximize-toggle`), Alt+Enter, and header double-click; state
  read from / written to `viewer.maximized_f3`; header with Phosphor file
  glyph + filename + secondary path + icon close (keeps `viewer-close`);
  toolbar with segmented mode control (testids kept), wrap toggle, new
  `viewer-search-open` / `viewer-goto-open` buttons; status bar carrying
  the existing `viewer-meta`/`viewer-path`/`viewer-mode`/`viewer-stats`
  spans; tokens only, both themes; regenerate `generated/api.ts`
- [x] 2.2 Vitest for the new chrome logic (maximize toggle + persistence
  calls, search/goto buttons hitting the controller, testid stability) in
  NEW test files; run contrast/row-motion gates; `tsc --noEmit`

## 3. Acceptance

- [x] 3.1 New Playwright spec (real webview): F3 opens ≥90% of the window;
  maximize button fills it edge to edge; Alt+Enter restores; preference
  survives close/reopen; search button opens the search bar; existing
  viewer specs re-run green
- [x] 3.2 spine.json evidence + e2e.json product-loop steps (+ runner
  script), `docs/running-helm.md` note for maximize/Alt+Enter
