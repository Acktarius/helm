## Why

Users who move to Helm already keep folder lists in other file managers, most often a Total Commander directory hotlist of dozens of entries. Retyping them is the largest obstacle between a TC user and a useful Favorites list. After 8b there is also no way to move Helm favorites to another machine except by copying a store file that contains machine-local connection IDs.

## What Changes

- Add roadmap item **F9** `favorites-import-export`. Implementation starts after `workspace-favorites-navigation` (8b) and `workspace-tui-redesign` (order 9) are complete and synced. There is no other hard dependency. If `favorite-places` (F3) or `favorite-dynamic-targets` (F6) have synced when this is implemented, the importer uses them. Otherwise it falls back as described in design.md.
- **Import sources.** Import reads each source as untrusted data and never executes anything.
  - Total Commander `wincmd.ini` `[DirMenu]`: `menuN`/`cmdN`/`pathN` keys, `-Name`/`--`/`-` menu markers, `&` accelerators, `%NAME%` variables, UTF-16LE files, and ANSI files with TC's per-value UTF-8 signature.
  - Double Commander's `doublecmd.xml` `DirectoryHotList`.
  - GTK bookmarks: `file://` and remote URIs with labels.
  - Windows Explorer Quick Access, Windows only. The route is shell namespace enumeration. Windows gives no documented way to tell pinned folders from frequent ones, so nothing is preselected and the user chooses.
  - Helm's own portable favorites file.
- **Finder sidebar import is deferred.** macOS keeps the sidebar in an undocumented archive whose format has changed between releases, and its supported API is deprecated.
- **Preview before anything changes.** Each candidate is classified as one of: new, already saved (same typed target), duplicate within the source, unsupported target, remote target without exactly one matching saved connection, unresolved variable, skipped command, or over the limit. Notes cover shared labels, flattened submenus, shortened labels, accelerator mapping, expanded variables and dropped second-pane targets. The preview is paged and machine-readable.
- **Flatten to one group level** (Decision 5). A top-level submenu becomes a group. Deeper submenu names become a label prefix. A digit accelerator `&1`…`&9` becomes a quick-key slot only when no other entry in the import uses that digit and the slot is free. Other accelerators are removed from labels.
- **Apply as one revision-checked transaction** through 8b's store. Import only appends records and groups. It never edits, reorders or removes existing favorites. One 8b Undo reverses the whole import. If the store changed since the preview, apply refuses and the preview is recomputed.
- **Export** writes a portable, versioned **Helm favorites file** (TOML). It contains no favorite or connection IDs and no credentials. Remote targets carry a non-secret connection descriptor that the importing machine can match. Export also writes **GTK bookmarks** as a lossy foreign format and reports what it dropped. It never overwrites an existing file without explicit confirmation, and never writes Helm's own store file. Session recents and `folder-suggestions` (F5) data are never exported (Decision 4).
- Add unbound, discoverable registry commands for import preview/apply/cancel and export, with typed API results.
- Add `helm-cli hotlist import --from <kind> [FILE] --dry-run` and `helm-cli hotlist export --format <helm|gtk> FILE`, plus workspace directive loops that include Undo.
- Add an **Import…/Export…** wizard to the desktop favorites manager. The TUI gets the CLI path and shows imported records after its external-change refresh.
- Add parser fixtures for every format, including hostile inputs. Update docs (`tc-migration.md` gains "Bring your directory hotlist") and ship a checked example file.

## Capabilities

### New Capabilities

- `favorites-interchange`: reading foreign and Helm favorites sources as bounded, untrusted input; the typed candidate model and preview classification; flattening, accelerator, variable, encoding and remote-matching rules; the portable Helm favorites file; GTK export; per-platform source availability.

### Modified Capabilities

- `hotlist-store`: batch import as one all-or-nothing, append-only, revision-checked transaction with a single Undo record. This builds on 8b's v2 store and adds a requirement without modifying 8b's.
- `frontend-api`: import preview/apply/cancel and export arguments, paged preview observations and typed outcomes.
- `command-registry`: discoverable, unbound import/export commands with availability metadata.
- `desktop-overlays`: the import/export wizard in 8b's favorites manager.
- `helm-cli-ls`: `helm-cli hotlist import|export` one-shot commands, a machine-readable dry run, and workspace directive coverage.
- `user-docs`: TC-migration and user-guide sections on importing and exporting favorites, including platform limits.

## Impact

- **Crates:** `helm-core` gets a new interchange module: pure parsers over bytes, the candidate model, preview/apply orchestration, and export writers. It also gets a batch-append transaction and Undo record on the 8b store, and new registry entries. `helm-core` gains direct use of `quick-xml` 0.41, already a direct dependency of `helm-platform`, and of workspace `blake3`. Both are already in the lockfile, so no new crate is added. `helm-platform` gets a Windows-only Quick Access enumeration behind a probe trait with a fake, and Windows ANSI code-page decoding. These need feature flags on the existing `windows` dependency only. `helm-api` gets query/command/result types and schema snapshots.
- **Apps:** `helm-cli` gets the `hotlist import|export` subcommands and workspace directive tests. `helm-desktop` gets gateway calls, the manager wizard and generated TypeScript. The wizard has no native file dialog: it uses a path field with 8b completion and the active pane's selected file, so no plugin dependency is added. `helm-tui` gets exhaustive matches for the new API variants and help text that points to `helm-cli`.
- **Docs and config:** `docs/tc-migration.md`, `docs/user-guide.md`, `docs/running-helm.md`, a new `crates/helm-core/favorites-export.toml.example`, fixtures under `crates/helm-core/tests/fixtures/favorites-interchange/`, command catalog/Keyboard Help text, API and catalog snapshots, and FAVORITES.md roadmap status at archive.
- **Dependencies:** 8b and order 9, complete and synced. The following are used when present and not required: F3 `favorite-places` (TC `pathN` / DC `Target` become pairs) and F6 `favorite-dynamic-targets` (`%NAME%` paths become dynamic targets). `folder-suggestions` (F5) data is excluded by rule. There is no ordering dependency on it.
- Implementation product e2e: executed CLI and native Windows wizard loops passed. [Evidence and platform limits](../../../../design/workspace-refresh/evidence/favorites-import-export/README.md) retain actual outcomes, advisory timing misses and earlier verification failures.

## Non-goals

- Importing or running hotlist commands. Command entries are skipped and reported.
- Finder sidebar import. Explorer pin-state detection through undocumented properties, context-menu verb handlers or `automaticDestinations-ms` files.
- Nested groups, tags, or merging into or overwriting existing favorites.
- Creating saved connections or storing credentials during import.
- Following TC `RedirectSection` or include files automatically.
- Exporting to TC or DC formats, or writing into another application's live configuration.
- Scheduled or continuous sync with other file managers. Importing suggestions or recents.
- A terminal import wizard.

## Decision record

This change is recorded as [ADR-0136](../../../../docs/adr/0136-favorite-imports-accept-bounded-navigation-data.md), covering bounded imports and append-only apply, and [ADR-0137](../../../../docs/adr/0137-portable-favorites-use-a-separate-public-schema.md), covering the independent portable document contract.
