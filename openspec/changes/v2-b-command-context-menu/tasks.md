## 1. Pure menu contract

- [x] 1.1 Add failing frontend tests for the ordered live-registry roster, missing and unbound commands, shortcut formatting, stable test ids, and semantic separators; implement the smallest pure projector that passes them.
- [x] 1.2 Add failing boundary-case tests for viewport clamping and resize/scroll dismissal; implement the fixed-position geometry model without reading panel or core state.
- [x] 1.3 Add failing keyboard-state tests for first focus, wrapped Arrow movement, Home/End, activation keys, Escape, and focus restoration; implement the pure menu controller contract.

## 2. Context menu component

- [x] 2.1 Add the portal-rendered menu component with menu/menuitem/separator semantics, live labels/bindings, stable hooks, measured viewport placement, outside/focus dismissal, and existing design-token styling.
- [x] 2.2 Wire row `contextmenu` and listbox Shift+F10 entry points so a non-cursor row uses the existing pointer route before open, the core cursor stays authoritative, and pane/tab/scroll changes close the menu.
- [x] 2.3 Add focused component/source checks for accessibility, portal ownership, no scroller clipping, and no direct bridge/gateway bypass; keep the frontend contrast and no-row-motion gates green.

## 3. Shell command path

- [x] 3.1 Route menu activation through the same shell command-id entry used by the palette and function-key bar, including overlay routing, name prompts, refresh classification, quick-view invalidation, and errors.
- [x] 3.2 Update the command-boundary inventory and add orchestration tests proving cursor placement completes before menu publication/action dispatch and a stale pane/tab cannot receive the action.
- [x] 3.3 Add a bounded desktop acceptance mode that targets a non-cursor fixture row and proves the core cursor plus one context action effect/order through production shell orchestration.

## 4. Product proof and handoff

- [ ] 4.1 Add a dedicated real-WebKit fixture/spec covering right-click View on a non-cursor row, prompt-backed rename, live bindings, viewport containment, Shift+F10 traversal, Escape dismissal, and actual focus restoration.
- [ ] 4.2 Update the affected capability docs and V2-b status without claiming drag/drop, F1 help, or final dual-input acceptance are complete.
- [ ] 4.3 Run the executable product loop: frontend unit/contrast/row-motion checks, production asset build, scoped desktop Rust tests, e2e-feature release build, and the dedicated real-WebKit context-menu spec; fix failures without lowering a gate.
