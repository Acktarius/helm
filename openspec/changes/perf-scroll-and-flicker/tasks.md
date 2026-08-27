# Tasks — perf-scroll-and-flicker

## 1. Core: reconciling window query (selection-model delta)

- [x] 1.1 `Workspace::query_list_window` reconciles the queried tab's
      enumeration epoch before answering: call the tab's
      `sync_enumeration_epoch` and, when it reports a rescan, cancel that
      tab's outstanding directory-size job (`size_jobs.remove(&tab)`) exactly
      as `active_tab_mut` does. Works for any queried tab, active or
      background. TDD in `crates/helm-core`: after a committed `Rescan` with
      no intervening command, `Query::ListWindow` answers with the cursor
      rebound to its recorded basename (when present in the new enumeration),
      empty selection decoration, and never a superseded id (selection-model
      delta scenario "The bounded window query reconciles like a command");
      plus a test that the size job is cancelled on the query path. Keep the
      existing "superseded id not resolvable" tests green — reads that are
      not this query still blank.

## 2. Frontend: refresh discipline under listing storms (file-panel delta)

- [x] 2.1 `FilePanel.tsx`: track the forced-`fetchWindow(true)` effect
      through `createMemo`s of `props.revision` and `props.total` (default
      value equality — the `tabIdentity`/`chromeIdentity` pattern) so a
      workspace snapshot refresh that changed neither value forces no window
      refetch in that pane. Vitest: with revision/total held constant, a new
      snapshot identity triggers zero forced fetches; a real revision bump
      still triggers exactly one.
- [x] 2.2 `main.tsx` listing-invalidation handler: keep the per-tab revision
      bump per event, but put the whole-workspace `refetch()` behind a
      single-flight-plus-one-trailing gate (same shape as `fetchWindow`'s
      active/queued pair). Vitest: a burst of N events while one refetch is
      in flight results in that refetch plus exactly one trailing rerun.

## 3. Frontend: held-key movement coalescing (desktop-shell delta)

- [x] 3.1 Per-hold resolution cache in `ChordResolver`: a bare single-chord
      key's supported cursor-movement `Command` resolution is cached and
      reused while the same physical key stays held, including repeats that
      arrive while the first resolution is in flight; invalidated on that
      key's `keyup`, window blur, and any non-movement feed;
      `Pending`/`Unbound`/non-movement commands never cached for coalescing.
      Requires routing `keyup`/blur signals into the resolver from
      `keyboardRoute.ts`/`main.tsx`. Vitest: repeats of a held chord issue
      one `ResolveChord`; release-then-press resolves again; a rebind between
      holds is honored.
- [x] 3.2 Movement coalescer replacing the shed rules: while a movement
      dispatch is in flight, absorb further bare movement presses into an
      ordered queue. Combine adjacent moves in the same direction (Up/PgUp
      rows together; Down/PgDn rows together), keep direction or addressed-
      pane changes as separate ordered runs, and let Home/End discard earlier
      queued work for the same pane while retaining other-pane work and later
      runs. Drain as
      `cursor.page_down {rows: n}` / `cursor.page_up {rows: n}` and
      `cursor.first`/`cursor.last`. Delete `MOVEMENT_BACKLOG_LIMIT` /
      `STALE_MOVEMENT_MS` and their shed paths. Multi-chord prefixes and
      non-movement commands bypass absorption; classification uses the core
      resolution and normalized args, so a rebound navigation key is never
      rewritten, explicit page rows still win, and a row-less page command
      measures its addressed pane. Vitest: exact edge-safe
      order for mixed up/down, paging, Home-then-delta; no press dropped; no
      timer; Space/Insert and a navigation key rebound to a non-movement
      command are never absorbed. Each real combined dispatch yields one
      executed outcome carrying its normalized rows through `keyboardRoute`
      to `handleExecutedCommand`, so the viewport scroll matches the cursor
      move rather than one hard-coded measured page.
- [x] 3.3 Preview at input rate: extend the ADR-0079 preview so page commands
      step ±rows in `onWillExecute`, and every press absorbed by the
      coalescer steps the preview by its contribution at absorption time;
      flushed dispatches promise the net landing so `reconcilePreview`
      consumes them in dispatch order without previewing a queued run twice;
      Home/End replace incompatible relative preview state before later
      deltas; failures discard the addressed pane's preview. Vitest on the
      preview chain; keep the existing cursor-scroll e2e spec green (it pins
      TC scrolling behavior), plus a real held-key case with repeated
      keydowns before one keyup.

## 4. Product loop

- [ ] 4.1 Product-loop acceptance: run the `e2e.json` steps green via
      `forge e2e run` — core reconcile tests, frontend unit suites, a build,
      and the real-webview cursor-scroll + smoke specs (harness per
      `apps/helm-desktop/frontend/e2e/README.md`).
