## 1. Consume design and guard existing seams

- [ ] 1.1 Verify settings/foundation are complete and consume their measured geometry. Enumerate current pane tests and the completed icon provider/fallback behavior.
- [ ] 1.2 Add regression coverage for full Name plus Ext display, footer capacity placement/state, independent cursor/selection and unchanged header/row alignment before implementing changed behavior.

## 2. Pane implementation

- [ ] 2.1 Rebuild tab, breadcrumb/filter, header and footer composition against the measured Daylight/Night regions, retaining pane-labeled semantics and the addressed command gateway.
- [ ] 2.2 Show full filenames in Name and preserve existing last-non-leading-dot Ext extraction/sort, exact accessible names and opaque activation identity; update the affected display tests.
- [ ] 2.3 Move capacity to one footer readout alongside count/selection summary, keeping cache hydration, pending/unavailable/zero/invalid arithmetic and no new polling. Remove duplicated capacity labels.
- [ ] 2.4 Apply vivid themed icons and shared filename/metadata roles through the existing bounded resolver and clamped icon box; retain generic fallback and avoid whole-list state or file probes.
- [ ] 2.5 Implement and capture active/inactive selected, cursor, selected+cursor, hover and keyboard-focus states; preserve keyboard target when the pointer moves.
- [ ] 2.6 Adapt long/remote paths, columns and filter by pane width; preserve refresh/locations, tabs, splitter, drag/context actions and loading/stalled/error/cancel/retry behavior.

## 3. Product and visual verification

- [ ] 3.1 Run frontend npm test and npm run build; exercise targeted live-pane-chrome, pane-capacity, mouse-pane-interactions, in-app-drag-drop, cursor-scroll-margin, listing-stall and responsive-layout real-webview targets.
- [ ] 3.2 Prove sorting/filtering/navigation and cross-pane copy through existing headless/product fixtures with actual row order and destination content assertions; count bounded listing/icon work rather than adding wall-clock test gates.
- [ ] 3.3 Capture and compare both pane regions in light/night, 25/50/75 percent splits, all density/icon combinations, and narrow/long-name/remote/failure states. Preserve the explicitly approved 27/33/39px foundation density contract.
- [ ] 3.4 Save actual product-loop results and region verdicts under design/workspace-refresh/evidence/workspace-pane-redesign, update docs and specs, review/fix/commit, then archive with the required ADR judgment.
