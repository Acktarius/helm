# Tasks

## 1. Core engine filters (helm-core)

- [x] 1.1 `regex` workspace dependency; `FindNameMatcher` with `;`
      multi-patterns, case sensitivity, regex (invalid → typed error)
- [x] 1.2 Content search: case-sensitive + whole-word modes, chunk-boundary
      safe; unit tests
- [x] 1.3 `FindFilters` (target/size/mtime/max_depth) in the walk; size
      filters select files only; scanned-entry counter on the session
- [x] 1.4 `FindStartArgs` extensions (optional, serde-defaulted, null-tolerant
      Deserialize preserved); regex validated at `find.start`
- [x] 1.5 `find.stop` command (keeps session queryable) + catalog entry;
      workspace tests per filter

## 2. API + CLI

- [x] 2.1 `FindResult.scanned`; dispatch fills it; insta schema snapshot
      updated deliberately; frontend TS types regenerated
- [x] 2.2 `helm-cli find` flags for every new filter; summary prints scanned
- [x] 2.3 CLI e2e: regex, size range, max-depth, match-case against a real
      temp tree

## 3. Desktop dialog redesign

- [x] 3.1 Controller: new form fields, size suffix parser, args marshalling
      (defaults omitted), `stop()`, scanned-aware footer
- [x] 3.2 Overlay: criteria grid, options, segmented target, Advanced
      section, columned results with icons, Start↔Stop; tokens only, no row
      motion; panel format helpers extracted to `panel/format.ts`
- [x] 3.3 Tests: controller suites + source-shape pins updated; vitest,
      typecheck, contrast, row-motion guards green
- [x] 3.4 e2e: `find-form-jump` / `find-failed-root` green against the real
      webview; visual evidence screenshots reviewed

## 4. Docs

- [x] 4.1 ADR-0073 for the `regex` dependency; `docs/tech-stack.md` row
- [x] 4.2 This change's spec deltas; archive on green
