# Tasks: first-class-file-preview

## 1. Core additions (position, extent, enablement)

- [x] 1.1 Text/hex window answers report byte position and indexed extent:
      byte positions already ride every text line (`byte_offset`) and hex
      row (`offset`) — no new window-level field; text windows gain
      `indexed_lines` (helm-api schema + snapshot + regenerated frontend
      types). Unit tests pin byte-position correctness at non-zero offsets
      (multi-byte text lines, non-zero hex rows) and the frontier
      extent/exhaustion off-by-one.
- [x] 1.2 Quick-view enablement into core: `Workspace.quick_view_enabled`
      flipped by `view.quick_toggle`, reported in `WorkspaceSnapshot`;
      session store gains optional `quick_view_enabled` with
      round-trip + absent-means-disabled loader tests; restore re-arms the
      quick-view session for the restored cursor target.
- [x] 1.3 `helm-cli` parity: `query session` prints the enablement flag;
      text windows print `indexed_lines= exhausted= first_byte=`; the
      persisted round trip is pinned core-side (session_store +
      session_persist tests) and the CLI line by the format test.

## 2. Shared FilePreview component

- [x] 2.1 `overlays/filePreview.ts` pure controller: source adapter
      (view | quick-view), virtualized window fetching reusing
      `panel/window.ts` arithmetic, single-flight + trailing rerun,
      generation guard keyed on (session, mode, path), `subscribe()`
      notifications, honest states (loading / unreadable / too-large /
      directory). Unit tests: scroll-driven window math, no stale paint,
      no not-loading flash between polls, single-flight under scroll bursts.
- [x] 2.2 `overlays/FilePreview.tsx` presentation: scroller with
      whole-file spacer (indexed prefix while text is unexhausted; exact
      for hex), syntax-span rendering via theme tokens (contrast-gated in
      all themes), wrap toggle (text mode), selectable text, position
      percentage in the meta line; row height from a per-surface CSS token.
- [x] 2.3 Source-shape audit pinning the fetch discipline (single-flight,
      subscribe wiring, generation guard) the way the panel audits pin
      theirs, so the livelock/manual-tick bug classes cannot regress here.

## 3. Mount in both surfaces

- [x] 3.1 `QuickViewPane` renders FilePreview with pane chrome (name, size,
      mode, %); wheel scrolls the preview without focus change; preview
      scroller stays out of the pane tab order; cursor-follow debounced
      (~120 ms trailing) over the existing revision bumps; delete the
      shell-local `QuickViewShellState` in favor of the core snapshot flag.
- [x] 3.2 `ViewerOverlay` renders FilePreview inside the modal (replaces
      the paged list, Next-page button, and offset goto form for text/hex;
      mode buttons and Esc/F3 close stay); viewer keyboard scrolls the
      preview (arrows / PgUp / PgDn / Home / End).
- [x] 3.3 Frontend unit suites updated for both components; full vitest,
      contrast, and row-motion gates green.

## 4. Product proof

- [x] 4.1 E2e (real webview): F3 deep-scroll a multi-thousand-line fixture
      by scrollbar and keys with bounded fetches and honest %; syntax spans
      present on a source fixture; wrap toggle changes layout; image
      too-large honesty unchanged.
- [x] 4.2 E2e: quick-view — enable, wheel-scroll the preview deep, cursor
      burst across files settles on the final file with no stale frame,
      chords stay live, toggle off restores the listing; restart restores
      enablement (session persistence).
- [x] 4.3 Real-input XTEST pass over the packaged app: held-arrow cursor
      burst with quick-view enabled (no stale frames, active pane stays
      responsive), wheel-scroll of the preview.
- [x] 4.4 Spine + integrity: record runtime evidence rows, `forge
      integrity-check`, full workspace test suites green.
