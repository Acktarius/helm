## 1. Viewer projection and geometry

- [x] 1.1 Add failing pure tests and implement saturating row/page/horizontal viewer movement, reset behavior, and unsigned goto parsing in a focused TUI viewer module
- [x] 1.2 Add failing pure tests and implement bounded text, hex, and image-metadata projection with clipping, encoding/state labels, empty payloads, and stale/error markers
- [x] 1.3 Extend responsive layout test-first for full-screen viewer, wide inactive-pane quick view, narrow full-width quick view, and minimum-size no-query geometry

## 2. Full-screen viewer lifecycle

- [x] 2.1 Wire resolved `view.open` success to explicit full-view input ownership and a viewport-bounded `Query::View`; prove failed open leaves browse and pane state intact
- [x] 2.2 Wire full-view row/page/horizontal/Home controls to bounded fresh queries without pane navigation, preserving and marking the last-good window on failures
- [x] 2.3 Wire `t`/`h`/`i`/`a` through `view.set_mode` and the `g` prompt through `view.goto`, with typed validation, success-only offset changes, and fresh queried results
- [x] 2.4 Wire Esc and resolved F3 through `view.close`, proving successful session cleanup and browse restoration, failed-close ownership, and suppression of unrelated browse/queue chords

## 3. Cursor-following quick view

- [x] 3.1 Wire resolved Ctrl+Q through `view.quick_toggle` and distinguish disabled, enabled-with-preview, enabled-with-no-file, and typed-error states from bounded `Query::QuickView`
- [x] 3.2 Render wide quick view in the inactive pane and narrow quick view as full-width replacement, proving resize changes presentation without changing either pane's core state
- [x] 3.3 Keep ordinary cursor navigation core-driven while refreshing quick view to the new file, and clear stale preview content for directories or unreadable targets
- [x] 3.4 Wire PgUp/PgDn/Left/Right/Home to preview-only movement, proving bounded page queries and unchanged active cursor/path while other browse commands retain their normal meaning

## 4. Rendering, independence, and regression coverage

- [x] 4.1 Render full-view and quick-view text, hex, image metadata, help, stale/error, and no-preview states through all four semantic TUI themes at wide, narrow, resized, and minimum geometries
- [x] 4.2 Prove F3 and quick-view sessions remain independent, closing F3 resumes the current preview, toggle-off restores exact pane/tab/cursor/selection/filter state, and no surface issues zero-length queries
- [x] 4.3 Add focused integration regressions for bounded query counts/lengths, exclusive input ownership, long content clipping, lossy encoding, and typed command/query failures

## 5. Product proof and handoff

- [ ] 5.1 Build the committed dependency-free PTY viewer harness with isolated fixture/settings/queue paths, distinct text and binary content, terminal resize control, work-based waits, and a probe command
- [ ] 5.2 Run the real release binary through F3 open→scroll→hex→close and Ctrl+Q enable→cursor-follow→narrow→wide→off→clean-exit; assert fixture-specific render changes, viewer cleanup, pane restoration, and a green `forge e2e run`
- [ ] 5.3 Update TUI operating docs and V2 progress notes to describe only the shipped viewer/quick-view behavior, then pass focused tests, TUI Clippy/format, strict OpenSpec validation, and scoped diff checks
