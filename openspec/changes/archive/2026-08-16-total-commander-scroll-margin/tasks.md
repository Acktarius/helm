## 1. Cursor scroll margin

- [x] 1.1 Replace the old edge-only reveal expectations with focused failing tests for the four-row top and bottom margins, listing boundaries, and short viewports; then implement the shared pure windowing arithmetic and record the green run.
- [x] 1.2 Update the `FilePanel` caller documentation and run its focused cursor-reveal, virtual-window, density, and source-wiring tests to prove both panes still use the bounded shared path.

## 2. Product proof and verification

- [x] 2.1 Add a focused real Tauri/WebKit regression that drives downward and upward Arrow navigation and proves the pane begins scrolling with four context rows still available.
- [x] 2.2 Run the affected frontend suite, strict typecheck/build, and scoped real-webview product loop; record the results.
- [x] 2.3 Prevent same-cursor bounded-window refreshes from re-centering a manually scrolled pane, add a real WebKit regression, and rerun the scoped product loop.
- [x] 2.4 Limit same-cursor suppression to the same listing identity, invalidate it when a real projection has no cursor, add filter/directory-state regression coverage, and rerun the scoped product loop.
- [x] 2.5 Include the stable find-results root and pattern in listing identity without using the changing hit count, and add focused replacement/streaming regression coverage.
