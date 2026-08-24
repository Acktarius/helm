# Tasks: viewer-search-and-navigation

## 1. Bounded core search engine

- [x] 1.1 Extract a reusable positional literal matcher from find-content and
      add a cancellable viewer-search worker that scans with bounded overlap,
      publishes byte progress, retains at most one candidate, handles ASCII
      case folding/exact case, and proves chunk-boundary, overlapping,
      forward/backward wrap, no-match, failure, cancellation, and maximum-read
      behavior with discriminating FakeVfs/read-spy tests.
- [x] 1.2 Integrate search and navigation state into `ViewerSession`: generation
      cancellation on replacement/mode/close/retarget, independent F3 and
      quick-view state, active-match/navigation revision, one-based bounded
      goto-line with out-of-range refusal, and window-local match spans. Add
      session/workspace tests proving stale workers cannot land and neither
      viewer target mutates the other.

## 2. Shared API and command contract

- [x] 2.1 Add and wire the typed viewer target, search/navigation command args,
      result/search/match/navigation DTOs, async failure kinds, registered
      handlers (including validated `view.quick_search_open`), and additive API
      schema/generated-type snapshots. Preserve `view.goto`; prove malformed
      criteria, missing/unsupported targets, target routing, enumeration/fuzzy
      discovery, serialization, and real domain effects through the registry
      and dispatch boundary.

## 3. Headless consumer

- [x] 3.1 Extend `helm-cli workspace` viewer command/query rendering and the
      one-shot viewer surface where appropriate so search phase/progress,
      active match, wrap, navigation target, no-match, and typed failures are
      script-readable for both F3 and quick-view targets. Add narrow CLI tests
      that assert domain output and wait on work/state rather than fixed sleeps.

## 4. Persisted Wrap settings

- [x] 4.1 Add optional `viewer.wrap_f3` and `viewer.wrap_quick_view` booleans to
      the typed v1 TOML schema, API settings snapshot/update path, examples,
      and `helm-cli settings` list/set surface. Tests prove absent=false,
      independent round-trip, atomic refusal, sibling preservation, and API
      snapshot coverage.
- [x] 4.2 Add separate keyboard-operable F3 Wrap and Quick View Wrap controls
      to the desktop Config UI Tools section. Reuse its write-then-readback
      discipline so a rejected save restores the stored state and shows the
      core reason; add focused controller/source tests for both controls and
      reachability.

## 5. Shared desktop search and navigation

- [ ] 5.1 Extend `filePreview.ts` with per-surface search drafts, typed command
      routing, single-flight polling only while searching, generation guards,
      settled/no-match/failed states, navigation-revision consumption, and
      UTF-8-byte-to-JavaScript-index match segmentation. Unit tests prove no
      stale paint, no poll after settlement, one scroll per revision, exact
      multibyte highlighting, and quick-view draft retention without auto-scan.
- [ ] 5.2 Extend `FilePreview.tsx` with the shared search/goto bar, Match case,
      status, active/all match marks, next/previous actions, one-based line
      validation, and honest loading/failure presentation while retaining the
      last good window. Persist each surface's Wrap toggle only after typed
      settings readback; add presentation and accessibility tests.
- [ ] 5.3 Wire F3 Ctrl+F and Ctrl+G plus quick-view Ctrl+Shift+F and Ctrl+G,
      Enter/Shift+Enter/Esc focus behavior, and the core-resolved
      `view.quick_search_open` route. Preserve Ctrl+F pane-filter ownership
      under quick view and existing F3/quick-view close/navigation behavior;
      update keymap snapshots, routing/suppression audits, and surface tests.

## 6. Product proof and documentation

- [ ] 6.1 Add a fixture-backed core/CLI product-loop script that opens both
      viewer targets, searches distinct repeated text, observes background
      progress/settlement, moves next/previous through a reported wrap, jumps
      to a line, proves no stale quick-view result after retarget, and
      round-trips the two Wrap settings through production commands.
- [ ] 6.2 Add real-webview Playwright coverage for F3 Ctrl+F search, marked
      match and goto landing, next/previous navigation, Ctrl+Q
      Ctrl+Shift+F search, quick-view retarget draft behavior, separate saved
      Wrap values, and the regression guard that Ctrl+F still focuses the
      active pane filter while quick view is visible.
- [ ] 6.3 Update scoped user/architecture docs and command/settings references,
      trace all downstream consumers, run the planned CLI and desktop steps
      through a green `forge e2e run`, and finish the spine/integrity evidence
      with production callers and domain-side-effect assertions for every
      capability row.
