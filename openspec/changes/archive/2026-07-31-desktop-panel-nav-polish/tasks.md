## 1. Scroll-follow + contrast

- [x] 1.1 Add `scrollTopToRevealCursor` (pure) + unit tests in `panel/window.ts`
- [x] 1.2 Wire FilePanel to apply reveal when `cursor_index` changes; refetch window if needed
- [x] 1.3 Strengthen selection/cursor tokens (+ light CSS if needed)

## 2. Refresh path + parent

- [x] 2.1 Classify executed command ids; skip full workspace `refetch` for cursor/selection-only; bump panel revision or re-query ListWindow instead
- [x] 2.2 Ensure `nav.parent` / path-changing commands still `refetch` workspace; add/adjust test coverage
- [x] 2.3 Docs: `docs/running-helm.md` note Backspace / Ctrl+PgUp for parent

## 3. Product loop

- [x] 3.1 Align e2e/spine (frontend unit tests and/or helm-cli keymap resolve parent)
- [x] 3.2 Operator brief stamped; `forge e2e run` green
