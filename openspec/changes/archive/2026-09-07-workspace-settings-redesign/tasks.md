## 1. Consume foundation and protect behavior

- [x] 1.1 Verify foundation is complete and use its measured manifest and shared roles; confirm themed icon-size APIs and all existing settings controls before changing markup.
- [x] 1.2 Add meaningful regression tests for modal chord suppression/focus return, independent choices, refused writes and rapid/out-of-order appearance updates; demonstrate newly expected behavior failing before its implementation.

## 2. Reference-matched Settings

- [x] 2.1 Build the measured sidebar/content/footer dialog layout with its existing four sections, close action, responsive internal scrolling and visible keyboard focus.
- [x] 2.2 Replace appearance option lists with the three principal visual theme tiles and a labeled additional-themes disclosure that retains and exposes active neutral Dark.
- [x] 2.3 Implement independent compact density/icon-size controls through existing typed persistence controllers with truthful pending, refusal and committed-state feedback.
- [x] 2.4 Build the bounded synthetic live sample and theme miniatures from shared row/icon roles; test sample geometry against real pane tokens and assert no real panel/file side effects.
- [x] 2.5 Implement the sidebar settings search over labels/descriptions with stable control targets, keyboard result activation, focus after section mount, no-results recovery and local Escape behavior; exclude private setting values.
- [x] 2.6 Restyle Keymap, Tools and General consistently while retaining each existing field, validation, conflict/reset/confirmation and explicit-save behavior.
- [x] 2.7 Bring Tools and General to the Appearance standard: grouped rows with bold label plus helper copy, segmented choice controls in place of stacked listboxes, switch-styled native checkboxes, an inline editor field with truthful saved/unsaved state, and a config-problems card; keep every control, test id, keyboard path and persistence contract.
- [x] 2.8 Bring Keymap to the Appearance standard: a described preset tile pair in place of the stacked listbox and the raw preset id, the sidebar's search chrome over the command filter, chord chips instead of plain text, and one bounded command card whose action bar stays on screen; keep every control, test id, keyboard path and rebind/unbind/reset persistence contract.

## 3. Product and visual verification

- [x] 3.1 Run frontend npm test and npm run build; run targeted config-ui-keyboard, config-ui-rebind, config-ui-viewer-wrap and config-ui-delete real-webview tests with the current instrumented binary.
- [x] 3.2 Extend native config e2e for search, neutral Dark access, theme/density/icon persistence across restart and refusal recovery; verify store values with the existing headless settings path. Do not replace the real store with UI-only fake success.
- [x] 3.3 Capture Appearance in Daylight/Night at the canonical frame, additional themes, other sections and search/error states at 1280×800 and 1024×768. Compare all dialog regions against the immutable reference and verify theme/density/icon combinations.
- [x] 3.4 Record actual e2e and region verdicts in design/workspace-refresh/evidence/workspace-settings-redesign; correct material discrepancies, update docs, review and commit, then archive with the required ADR judgment.
