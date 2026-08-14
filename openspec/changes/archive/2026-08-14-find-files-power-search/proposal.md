# find-files-power-search

## Why

The Alt+F7 find dialog shipped in phase-6/phase-7-iii as a bare three-input
form (name / content / root) with a plain path-only results list — visibly
below the app's design bar and far below the Total Commander / Double
Commander / Everything search feature matrix users expect from a dual-pane
file manager.

## What Changes

- **Core engine filters** (`helm-core/src/find`): case-sensitive name match,
  regex name patterns (new `regex` workspace dependency — ADR-0073),
  `;`-separated multi-patterns, whole-word + case-sensitive content search,
  file/dir targeting, size range (files only), mtime range, and max walk
  depth. Invalid regex fails `find.start` immediately with a typed error.
- **`find.stop` command**: halts the walk but keeps the session queryable
  (unlike `find.cancel`, which drops it) — powers the Stop button.
- **Progress honesty**: the engine counts scanned entries; `FindResult`
  (helm-api) carries `scanned` for the UI/CLI.
- **helm-cli**: `find` grows `--match-case --regex --whole-words --target
  --min-size --max-size --modified-within-days --max-depth`, each omitted
  from the wire args when unused (serde defaults keep old clients working).
- **Desktop dialog redesign** (`FindOverlay.tsx`): labeled criteria grid,
  options checkboxes, Files/Directories/All segmented control, collapsible
  Advanced section (size with K/M/G suffixes, modified presets, max depth),
  columned results (type icon, name + parent path, size, modified — panel
  formatting helpers extracted to `panel/format.ts`), scanned-aware footer,
  Start↔Stop. Night Helm Mk II tokens only; no row motion.

**Not in this change (DEFERRED):** search presets/history, duplicate finder,
content regex (chunk-boundary semantics), exclude patterns (`|name`),
follow-symlinks toggle, archive-specific options (VFS roots already reach
archives), TUI surface for the new filters (wire-compatible defaults keep it
working).

## Capabilities

### Modified Capabilities

- `find-files`: engine gains the filter matrix, `find.stop`, and the scanned
  counter; CLI drives the new flags end-to-end.
- `desktop-find`: the panel gains the full criteria UI, columned results,
  scanned-aware footer, and Stop.

## Impact

- **API**: `FindResult` gains required `scanned: u64` (transient query
  response; schema snapshot updated deliberately, TS types regenerated).
  `FindStartArgs` extensions are all optional — backward compatible.
- **Dependencies**: `regex` added as a workspace dependency (ADR-0073).
- **Specs**: `openspec/specs/find-files`, `openspec/specs/desktop-find`.
- **Code**: `crates/helm-core` (find engine, args, workspace, catalog),
  `crates/helm-api` (FindResult), `apps/helm-cli` (flags + e2e),
  `apps/helm-desktop/frontend` (overlay, controller, styles, tests),
  `apps/helm-tui` (test-only FindResult constructors).
- **e2e**: `find-form-jump.spec.ts` reads the hit leaf from the columned
  row's name cell.

## Decision record

ADR-0073 (`docs/adr/0073-regex-for-find-name-patterns.md`) records the one
architectural decision in this change: adopting the `regex` crate for find
name patterns (names only; content regex deferred). The remaining work —
filter matrix, `find.stop`, scanned progress, dialog redesign — follows the
existing find-as-virtual-listing architecture (ADR-0041) and the Night Helm
Mk II identity (ADR-0072) without new direction.
