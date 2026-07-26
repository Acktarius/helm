## Context

Phase 0 left a sync, iterator-based `VfsProvider` skeleton, a UTF-8-only
`VPath`, a materialize-then-sort `ListingTable` with a fixed ordering, a
`FakeVfs`, and `helm-cli ls` over fixtures. No code touches a real disk.
Phase 1 (MVP-PLAN §2) builds the performance-critical heart headless:
finalized trait, local provider, real listing engine, budgets enforced.
Full brainstorm record: `.forge/sessions/20260724T060934Z-phase-1-vfs-listing-a9cb36/brainstorm/`.

Constraints: no-panic core crates; ≥ 90% coverage on `helm-core`/`helm-vfs`;
budgets are CI-enforced regression tests; the `helm-api` snapshot guards the
P2 boundary; everything testable via `FakeVfs` first, real disk second.

## Goals / Non-Goals

**Goals:**

- `VfsProvider` contract final enough that archives (Phase 4) and remote
  (Phase 5) are new implementations, not trait changes.
- Local disk provider correct on Linux/Windows/macOS including symlinks,
  hidden flags, hostile filenames, long paths, watch.
- Listing engine meets budgets: 100k enumerate < 150 ms, re-sort < 50 ms,
  filter keystroke < 30 ms (strict on reference hardware; ×multiplier in CI).
- Full headless exercise via `helm-cli`; mutation baseline established.

**Non-Goals:**

- Async runtime / async trait (revisit at the provider edge in Phase 5).
- Archive/remote providers, operation engine, any UI, Tauri IPC benches
  (R2 spike belongs to Phase 2).
- Selection/cursor state (Phase 2 per ARCHITECTURE §5.3 — engine only needs
  stable IDs so it can host them later).

## Decisions

1. **Sync trait + engine worker threads** (over async trait now, or a hybrid
   facade). Local disk I/O is blocking anyway; sync keeps providers trivially
   testable and object-safe. Streaming/watch cross threads via channels; the
   engine owns the threads, so the API surface never blocks.

2. **`VfsName` wraps `OsString`** (over UTF-8 `String` with skip or lossy
   conversion). A file manager must list and operate on every real file;
   lossy names would silently target wrong paths on rename/delete. Display
   is lossy UTF-8, cached; operations use the exact `OsStr`. `VPath`
   segments become `VfsName`s; `parse`/`display` round-trip holds for UTF-8
   paths, non-UTF-8 paths are built via `from_os_path`/`push`.

3. **`MountTable` designed now, one mount registered** — longest-prefix
   resolution `VPath → (provider, relative VPath)`. Unix mounts `/`;
   Windows mounts each drive at `/<letter>` and `from_os_path` maps
   `C:\foo` → `/C/foo`. Archives/remote later add mounts, not trait surface.

4. **Columnar table + permutation views** (over `Vec<Row>` + indices, or
   immutable snapshot generations). Struct-of-arrays keyed by stable
   `EntryId (u32)`: name arena (raw OS bytes, cached lossy display, cached
   casefold), size/mtime columns, flags bitfield; free list for removals.
   Sort is a permutation vec; filter is a subset of it; `query_window`
   reads the active view. Cache-friendly at 100k and gives Phase 2 stable
   IDs for selection.

5. **Sort/filter semantics**: stable, dirs-first, natural ordering
   (`file2` < `file10`), case-insensitive; keys name/ext/size/mtime,
   asc/desc. Filter is case-insensitive substring over cached casefolded
   names, glob (`*`/`?`) when the pattern contains wildcards; incremental
   narrowing on appended characters, recompute from full set on backspace.

6. **Enumeration sessions stream**: a worker thread pulls the provider's
   `ListingStream` in batches into the table; partial results queryable
   immediately; a generation counter bumps as batches land — never blocks
   the API surface on I/O (P1 rule).

7. **Watch is engine-debounced** (~50 ms under an injected `Clock` — a
   deterministic stepped clock in tests, `SystemClock` in production;
   provider streams raw events). Patches are in-place: binary-search
   insert/remove against the sort key per event, full re-sort fallback past
   a pending threshold; consumers get `ListingUpdated { generation, total }`,
   never a re-listing. `notify` maps unmappable/overflow to `Rescan`.

8. **Budget gate = budget × `HELM_BENCH_MULTIPLIER`** (≈3× on shared
   runners), hard CI failure; strict numbers verified on reference hardware
   via `helm-cli bench --check` and recorded in `docs/benchmarks.md`.
   Rejected: strict-on-CI (flaky red trains people to ignore benchmarks)
   and trend-only (no teeth).

## Risks / Trade-offs

- [`notify` backend quirks differ per OS (coalescing, rename pairs,
  overflow)] → map anything ambiguous to `Rescan`; engine treats `Rescan`
  as re-enumerate; scripted watch streams in `FakeVfs` test the engine
  independent of `notify`.
- [Non-UTF-8 names are hard to exercise on macOS (APFS enforces UTF-8) and
  Windows] → fixture library carries per-OS applicability flags; the
  encoding round-trip is additionally covered cross-platform via `FakeVfs`.
- [Columnar plumbing is more code than a row vec] → accepted consciously
  (ARCHITECTURE commits to columnar); mitigated by property tests over the
  view invariants and ≥ 90% coverage.
- [Casefold/natural-order collation choices can differ from TC in edge
  cases] → semantics pinned by unit tests now; locale-aware collation is
  explicitly deferred.
- [Shared-runner multiplier could mask a real ~2× regression in CI] →
  strict reference-hardware check at phase exit, recorded in
  `docs/benchmarks.md`. **Partially unmitigated, deliberately**: the planned
  "Criterion trend history" does not exist — CI runs Criterion as a `--test`
  smoke gate only (no `--save-baseline`/`--baseline`), so nothing automated
  watches for drift between calibrations. A regression that stays under
  budget × multiplier passes CI and is caught only by re-calibrating by hand.
  `docs/benchmarks.md` states this trade explicitly rather than implying the
  gate is tighter than it is.

## Migration Plan

In-workspace consumers only. One change, sequenced: `helm-vfs` types →
`FakeVfs`/testkit → engine → `helm-api` v1 + snapshot (same-PR bump per
regression contract) → CLI → benches/CI gate. No external rollback story
needed; revert is `git revert` of the change.

## Open Questions

None blocking — collation/locale and async providers are explicitly
deferred (recorded above).
