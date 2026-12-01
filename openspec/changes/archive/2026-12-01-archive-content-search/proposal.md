## Why

Total Commander's `Alt+F7` Find Files dialog has a "Search archives" checkbox that lets users locate a filename or text string buried inside `.zip`, `.tar.gz`, or `.7z` archives without manually mounting or extracting every archive first. Today Helm's Find skips inside archive files unless the user has already mounted and navigated into a single archive.

## What Changes

- **Opt-in `search_archives` criterion in `find-files`:** add `search_archives: bool` (default `false`) and optional `max_archive_depth: u8` (default `2`) to `FindCriteria`.
- **Bounded, untrusted-input-safe archive traversal:** when enabled, Find detects supported archive files (`.zip`, `.tar`, `.tar.gz`, `.tgz`, `.7z`, feature-gated `.rar`) via the existing archive sniffer, inspects member names against the Find name/size/date filters, and runs chunked streaming content search on matching members when content search is active.
- **Strict safety caps and truthful coverage:** enforce hard decompression/nesting budgets (max uncompressed bytes scanned per member, max bytes per archive, zip-bomb ratio guard, max archive nesting depth) and record encrypted, corrupt, or cap-exceeded archives honestly in Find's coverage report without failing the whole search or panicking.
- **Jump & Feed-to-listbox into archives:** jumping to an archive hit automatically mounts the containing archive(s) and positions the cursor on the matched member; feeding results to listbox allows `F3` View, `F5` Copy out, and `file.copy_path` directly on archive hits.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `find-files`: add opt-in `search_archives` traversal with bounded decompression/depth safety guards, truthful archive coverage counters, and auto-mount jump semantics.
- `desktop-find`: expose the "Search archives" toggle and display archive coverage / skipped-archive notices alongside existing content-coverage notes.
- `frontend-api`: additive `search_archives`, `max_archive_depth`, and archive coverage counters on Find criteria/status snapshots.

## Impact

- `crates/helm-core`: archive inspection inside `FindSession` reusing `helm-vfs` archive sniffer/readers without leaving permanent mounts open during walk; auto-mount on `find.jump`; updated snapshots.
- `crates/helm-api`: additive Find criteria and progress/coverage fields; schema snapshots.
- `apps/helm-cli`, `apps/helm-desktop`, `apps/helm-tui`: `--search-archives` CLI flag, Desktop/TUI Find dialog checkbox and coverage summary.
- Docs: update `docs/user-guide.md` and `docs/tc-migration.md`.

## Decision record

This change is recorded as ADR-0154 (`docs/adr/0154-ephemeral-archive-search-and-on-demand-mount.md`).
