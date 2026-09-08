## 1. Protect routing and command access

- [x] 1.1 Verify prior redesign changes are complete and read their region evidence; inventory existing toolbar/fn-bar/queue/Undo/menu commands so no action disappears.
- [x] 1.2 Add failing tests for toolbar active-pane routing, compact labels/live binding caps after rebind, Delete alias selection, relocated Find/menu access with fn-bar hidden, and single-versus-multiple-job action targeting.

## 2. Main-window implementation

- [x] 2.1 Build the measured toolbar and app-owned frame with back/forward/up, Locations, New folder, Quick view, Find files and Settings; preserve native OS decorations and the real app icon.
- [x] 2.2 Route toolbar commands and overlays through the existing gateway/helpers; update the command-boundary inventory and adversarial context-overlap tests for new dispatch sites.
- [ ] 2.3 Implement the eight-action shortcut bar with typed compact labels, live keys/full accessible titles and persisted hide behavior; move Find and Settings/Help/Themes access into the toolbar without changing core keybindings.
- [ ] 2.4 Restyle the activity strip for real single-job details and valid addressed controls, aggregate/multi-job panel access, truthful indeterminate/error/recovery states and compact idle status; retain global Undo.
- [ ] 2.5 Complete window-width adaptation and focus order so toolbar overflow and bottom-bar visibility preserve keyboard and pointer access without clipping panes.

## 3. Final acceptance

- [ ] 3.1 Run frontend npm test and npm run build; run affected native function-key-bar, command-context-menu, global-undo, v2-b-workflows and responsive-layout suites plus redesigned settings/pane visual targets on the exact current instrumented binary.
- [ ] 3.2 Exercise independent pointer-only and keyboard-only file workflows, including right-pane operations, a refused settings write, pause/cancel and recovery. Assert file content, job state and persisted settings through the existing product/headless paths.
- [ ] 3.3 Capture canonical Daylight and Night whole windows and Appearance-in-context; compare every manifest region with immutable references, including all enumerated corrections. Fix material visual drift before accepting any regression golden.
- [ ] 3.4 Complete supplemental state/viewport/theme/density/icon-size and supported high-DPI checks; rerun existing contrast, row-motion, icon-clamp and applicable performance checks without relaxing budgets or running unrequested soak tests.
- [ ] 3.5 Record actual e2e outcomes, region-by-region verdicts, platform limitations and accepted-render baseline provenance in design/workspace-refresh/evidence/workspace-shell-redesign. Present the completed visual result with any unresolved differences explicitly listed; material unapproved differences mean unfinished.
- [ ] 3.6 Update user-guide images and redesign/identity references from the final rendered app, review and fix findings, commit, and archive with ADR judgment only after all required gates and tasks pass.
