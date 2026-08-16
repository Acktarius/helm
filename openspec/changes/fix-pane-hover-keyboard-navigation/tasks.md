## 1. Passive row hover

- [x] 1.1 Add a focused regression test that rejects any file-row hover paint, record it failing against the current CSS, remove the hover background, and record the same test passing.
- [x] 1.2 Run the focused existing pointer, context-menu, selection, and drag tests to prove their behavior remains unchanged.

## 2. Product proof and verification

- [ ] 2.1 Extend the real desktop-webview mouse-navigation test to keep the pointer over a non-cursor row, navigate by arrow key, and prove only the core cursor is visually marked while click-to-cursor still works.
- [ ] 2.2 Run the scoped frontend suite, typecheck/build, and the affected real-webview product loop; record the results.
