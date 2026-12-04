## Why

Find (`Alt+F7`, `find-files`) walks every folder under its roots through `VfsProvider::list`. A name search over a whole local drive therefore costs minutes, while the operating system or a widely installed tool often already keeps a filename index that answers the same question in well under a second. Total Commander and Directory Opus can hand name searches to voidtools Everything, Finder and ForkLift use Spotlight (`mdfind`), and Linux desktops commonly ship `plocate`/`locate`. Helm has no way to use any of them. The roadmap lists a "Helm Index" only as a distant strategic candidate (`docs/roadmap.md` §6). This change closes the competitor gap without Helm building, storing or running an index of its own.

## What Changes

- **Optional system-index port in `helm-platform`:** a `NameIndex` port with three native backends: Everything on Windows (documented IPC protocol, no bundled DLL or `es.exe`), Spotlight on macOS (`/usr/bin/mdfind`, `mdutil -s` for coverage) and `plocate`, falling back to `mlocate`, on Linux (database age from the database file). Each backend reports whether it is available, which roots it covers, how fresh it is and which known omissions it has. Each backend returns candidate paths for one name alternative. The backend query must match the same paths as Helm's matcher or more, never fewer. A pattern that cannot be translated safely is not sent to the index.
- **Find can answer name searches from the index:** a new `index` criterion (`off` / `auto` / `require`) on `find.start`. When it is omitted, the criterion comes from a new setting. With `auto`, each local root covered by an available index is answered from the index. Roots that are not covered, or criteria the index cannot pre-filter (content, regex, relative-path target, archive search, empty name), are searched by the existing walk. Find reports why it walked. `require` uses the index or fails `find.start` with a typed error, before the previous session is touched.
- **Index candidates are checked before they become hits:** every candidate must pass the unchanged Find matcher plus fresh metadata from the local provider. The candidate must still exist, and root containment, depth, kind, size, date, hidden handling, exclusions and the "no directory-link traversal" rule are checked the same way as in the walk. Deleted or changed entries are dropped and counted as stale index entries. Index results can therefore miss files the index has not seen yet, or files it omits, but never report a file that is not there.
- **Results show they came from the index:** the find status reports per root whether it came from the index or the walk, plus the backend, its freshness (live or "updated N hours ago"), known omissions, the fallback reason and the stale-entry count. An index-answered search is never labelled as a complete folder search. Desktop and TUI show this information and offer **Search folders instead**, which runs the same criteria again through the walk.
- **Index results use the existing result flow:** checked hits go into the existing session hit table in bounded batches. Bounded windows, refinement, jump, feed-to-pane, Stop, Cancel and multi-rename work unchanged. Each root has a fixed candidate limit; exceeding it is reported as truncated coverage.
- **Setting `find.use_system_index`** (`off` | `auto`, default `off`): "Fast name search with the system index". It is reachable from desktop Settings, TUI Settings and `helm-cli settings` with `--json` and a dry run. The setting shows the current index availability beside it.
- **Headless proof:** `helm-cli find --index off|auto|require`, `helm-cli find index-status --json`, and a `--name-index-fixture` injection (dev-fixtures) backed by a `FakeNameIndex` in `helm-testkit`.
- **Go to (R2) and filename quick search are deliberately unchanged:** folder search must not perform I/O or start external processes during a query, and quick search only works over the visible listing. Neither may call an indexer. See design D8.

## Capabilities

### New Capabilities

- `indexed-name-search`: The optional system name-index port, its native backends and fake, coverage, freshness and omission reporting, candidate translation (same matches or more), the availability query, and the rule that only explicit Find searches use it.

### Modified Capabilities

- `find-files`: `index` criterion and default from settings, choosing index or walk for each root, checking candidates before they become hits, fallback and `require` errors, index-aware progress and outcome, CLI flags.
- `desktop-find`: Search-method control with live availability, index source and freshness in results, and the **Search folders instead** action.
- `helm-tui`: Search-method field in the search workspace, plus index source, freshness and fallback in its status.
- `frontend-api`: Additive `FindIndexMode` criterion, `FindSource`/index status fields, `Query::FindIndexStatus`, typed `IndexUnavailable` error, and a deliberate snapshot bump.
- `settings-store`: `find.use_system_index` setting.

## Impact

- `crates/helm-platform`: new `name_index` module (port, types, `NativeNameIndex` selector, three `#[cfg(target_os)]` backends). Uses only the existing `windows` 0.61 crate plus the `Win32_System_DataExchange` feature for `COPYDATASTRUCT`, and `std::process` for `mdfind`/`mdutil`/`plocate`. **No new third-party crate.**
- `crates/helm-testkit`: `FakeNameIndex` with scripted availability, coverage, freshness and faults, and a builder from a `FakeVfs` tree.
- `crates/helm-core`: find engine index source (eligibility, root choice, candidate translation and checking, bounded ancestor cache, caps, cancellation), `find.use_system_index` setting, `Query::FindIndexStatus` with a short-lived probe cache, workspace injection of the port.
- `crates/helm-api`: additive criterion, status, query and error shapes, plus a schema snapshot bump.
- `apps/helm-cli`, `apps/helm-desktop`, `apps/helm-tui`: the controls and labels described above, and `helm-cli settings --json`/`--dry-run` for this key, which rule 12 requires (D10).
- Docs: new ADR (system indexers as an optional Find source; no Helm-owned index), `docs/tech-stack.md` (helm-platform row), `docs/user-guide.md`, `docs/tc-migration.md` (Everything integration), `docs/agent-settings-guide.md`, settings example, `docs/roadmap.md` (§8 status).
- **Platform limits:** Everything must be installed and running, Spotlight indexing must be enabled for the volume, and `plocate`/`mlocate` must be installed with a readable database. Without these, `auto` walks and `require` fails. Native backends can be checked at runtime only on platforms available to the implementer; the others are compile- and unit-tested only, and the change reports that honestly.

## Decision record

This change is recorded as ADR-0166 (docs/adr/0166-use-os-name-indexers-as-an-optional-find-source.md).
