## Why

Teams keep the same few deep folders in every repository — docs, build output, logs, fixtures — and each person re-saves them as personal favorites or retypes them. A small checked-in `.helm/places.toml` lets a folder offer those shortcuts to everyone working under it, shareable through git, without turning shared data into something that can run commands or reach outside the project (FAVORITES.md follow-on F8; Decision 6: entries only navigate, imported/project data is untrusted).

## What Changes

- Discover the nearest `.helm/places.toml` above a pane's folder after each successful navigation, on local providers only, through a bounded asynchronous ancestor walk (at most 32 folders) with a session cache and explicit invalidation. Picker opening and warm search never read the disk (P1). The nearest project file wins; nested projects do not merge.
- Define a strict, versioned, navigation-only file schema: `version = 1` plus up to 100 `[[place]]` entries with `label`, `target` (a literal path relative to the project root) and optional `group`. Unknown fields, commands, absolute paths, `..`/`.` segments, expansions, non-portable names, control/bidi characters and files over 64 KiB are rejected. A malformed file contributes no entries and shows bounded diagnostics; browsing is never blocked.
- Confine every target to its project root: lexically at parse time (no escape syntax is accepted, so no normalization is needed), and at activation by a bounded non-following check that refuses any symbolic link or junction between the project root and the target. The discovery walk itself never follows a link for `.helm` or `places.toml`.
- Show a **Project** section in 8b's Favorites & folders picker (and TUI picker), named after the project root folder, with a Project source filter and badge. Entries search, rank, deduplicate against favorites/recents by typed target, and open through 8b's shared activation modes. **Add to favorites** copies an entry into the personal store; **Show places file** navigates to the file. Helm never writes `.helm/places.toml`.
- Add typed setting `navigation.project_places` (default `true`); disabling stops discovery I/O, drops cached data and hides the section.
- Add headless `helm-cli project-places list <path>` / `check <file>` and workspace-script `query project-places <left|right>`, plus reload/show-file/add-to-favorites commands in the shared registry.
- Additive API only: a new query, new result source/status values and typed errors under the repository's version narrative. Not **BREAKING** for stored data; no store migration.

## Capabilities

### New Capabilities

- `project-places`: `.helm/places.toml` discovery, schema and limits, root confinement and link refusal, cache/invalidation, diagnostics and the disable setting's effect.

### Modified Capabilities

- `folder-navigation`: project places join 8b's folder query (source, ranking, dedupe with favorites/recents, filter), activation adds the link check, pick-only returns project provenance. (Capability introduced by 8b; this change adds requirements only.)
- `frontend-api`: `Query::ProjectPlaces`, project source/status in folder results, invalidation event and typed project-place errors.
- `command-registry`: reload, show-file and add-to-favorites project commands with availability metadata.
- `settings-store`: `navigation.project_places` boolean.
- `desktop-overlays`: Project section, badge, diagnostics row and actions in the picker.
- `desktop-config-ui`: toggle for project places in the Config UI.
- `helm-tui`: Project section parity in the terminal picker.
- `helm-cli-ls`: `project-places list|check` and `query project-places`.
- `local-provider`: bounded no-follow read of a small regular file (no link following, no blocking on special files).

## Impact

`helm-core` (new project-places module, workspace navigation hook, folder query, settings), `helm-vfs`/`helm-testkit` (optional bounded no-follow regular-file read, default unsupported, implemented by the local provider and FakeVfs; a FakeVfs link node for tests), `helm-api` (query, sources, errors, schema/TS snapshots), `helm-cli`, desktop gateway/picker/config UI, `helm-tui` picker. Docs: `docs/user-guide.md`, `docs/running-helm.md`, `docs/tc-migration.md`, a checked `places.toml.example`, `settings.toml.example`. Reuses existing `toml`/`serde`; no new dependency.

Depends on `workspace-favorites-navigation` (8b: folder query, activation modes, pick-only, `navigation` settings section) and `workspace-tui-redesign` (order 9: terminal picker), both completed and synced. Presentation in `favorites-quick-access` (F2) is by reference through the same query; no other sibling is a dependency. Planning product e2e: `notApplicable` — planning artifacts only; implementation pending.

## Non-goals

Writing or editing `.helm/places.toml` from Helm; merging nested project files; project places on remote, archive, network-classified or virtual routes; commands, scripts, environment variables, templates or `@alias` expansion in targets (F4/F6 stay personal-favorite features); per-project keymaps, settings or view presets; trust prompts (confinement makes entries harmless navigation); quick-key slots or per-entry bindings for project entries.

## Implementation outcome

Implemented and independently reviewed in groups through verification. The actual
four-step CLI/Windows desktop/native PTY product loop passed on 2026-11-08;
desktop acceptance passed 323 assertions across four configurations with 14 captures.
The earlier planning-only e2e note above describes proposal creation, not this
implementation's acceptance. See the [execution index](../../../../design/workspace-refresh/evidence/project-places/README.md)
for exact commands, baseline failures retained at the user's instruction, missed
debug/VM timing goals and missing Linux/macOS execution. The [independent final
review](../../../../design/workspace-refresh/evidence/project-places/execution-receipts/20261108-final/final-review/final-review.md)
is READY at corrected-source checkpoint `5e15a4d9`, confirms the native-root
identity correction and finds no new blockers. It retains the documented baseline,
formatting, timing and platform limits.

## Decision record

This change is recorded as [ADR-0135](../../../../docs/adr/0135-project-local-places-are-confined-navigation-data.md)
(docs/adr/0135-project-local-places-are-confined-navigation-data.md).
