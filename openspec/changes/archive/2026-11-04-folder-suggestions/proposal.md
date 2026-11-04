## Why

8b's recent folders vanish at every restart, so the folders a user returns to week after week must be saved by hand or found again by typing. Decision 4 (FAVORITES.md, September 29) chose durable learned suggestions, on by default for local folders, with strict privacy guardrails and one condition: they ship on by default only after a measurement shows they beat plain recency.

## What Changes

- Add a durable **folder-suggestions** store, separate from `hotlist.toml`. It holds at most 500 local folders. Each entry has only a path, a decayed visit count and a last-visit UTC date: no timestamps, no visit sequence, no files. Ranking is an exponentially decayed visit count with a 7-day half-life (chosen by the gate's scripted sweep from 7, 14 and 30 days; 14 was the pre-registered starting value). Pruning is deterministic: entries fall below a score floor, and the lowest score is evicted when the store is full. Writes are atomic and cross-process safe. A corrupt file is backed up and the store starts empty, without a crash. A file written by a newer version is left untouched.
- Record visits from 8b's accounting of successful visits (the same events that feed session recents). Only eligible local folders are recorded. Always excluded: temp, trash, Helm's own data folder, remote/virtual/archive routes, and folders on volumes whose kind is unknown. Network and removable volumes are excluded unless the user turns on their include setting. User exclusion patterns are also honored.
- Add **Suggested** as a folder source in 8b's picker. The empty All view shows up to 5 suggestions after the favorites and before the recents. A Suggested filter lists every suggestion. Among non-favorite results in the same match class, search ties are ranked by score. Saved favorites are never reordered or duplicated. A warm query does no directory, metadata or network I/O.
- Add **Forget** (with an optional "Never suggest this folder") per entry, **Clear all** and a master setting. Turning suggestions off, including by turning off 8b's `navigation.record_recent_folders`, deletes the file, its temp siblings and its backups.
- Add typed settings to `[navigation]`: `folder_suggestions`, `suggest_network_folders`, `suggest_removable_folders` and `suggestion_exclusions` (bounded glob patterns). Add a cached **removable-media** classification to platform drive entries.
- Add a **measurement gate**. A deterministic evaluator replays two datasets through the real core matcher: a committed, seeded corpus of scripted scenarios, and at least one opt-in local trace, which is recorded only when `HELM_SUGGESTIONS_TRACE` is set and is never committed. The evaluator compares decayed ranking with durable plain recency using keystrokes to reach the intended destination as the primary metric. The default of `navigation.folder_suggestions` is `true` only when the recorded gate passes, and a regression test ties the compiled default to the checked-in gate result.
- Add `helm-cli suggestions list|forget|clear|evaluate`, workspace store and day-injection flags, and typed API queries and commands. Update the desktop picker, desktop Settings, the order-9 TUI picker and settings, the privacy documentation, the config examples and the API snapshots.

## Capabilities

### New Capabilities

- `folder-suggestions`: durable decayed visit ranking: store schema, limits, pruning, exclusions, eligibility, Forget/Clear/disable deletion, corruption handling, cross-process writes, the measurement gate and default flag, the opt-in trace, and the helm-cli commands.

### Modified Capabilities

- `folder-navigation` (introduced by 8b; added requirements only): Suggested as a query source, the empty-view section, the filter, the tie-break among non-favorites, and a bounded window for consumers such as F2's quick menu.
- `settings-store`: `[navigation]` suggestion fields with a gate-bound default, include toggles and bounded exclusion patterns.
- `platform-drives`: cached removable-media classification on drive entries.
- `frontend-api`: paged suggestion observation, Forget/Clear results, the Suggested source in folder results, and store status and diagnostics.
- `command-registry`: unbound, discoverable Forget suggestion and Clear suggestions commands.
- `desktop-overlays`: Suggested section, filter and row actions in the Favorites & folders picker.
- `desktop-config-ui`: suggestion toggles, exclusions editor, Clear all confirmation, and the diagnostics entry.
- `helm-tui`: Suggested section, filter, row actions and settings in the order-9 terminal picker.
- `user-docs`: a privacy explanation of what is learned and stored and how to forget it or turn it off.

## Impact

- **Crates:** `helm-core` gets a new store module beside `hotlist_store.rs`, workspace visit hooks, query source and ranking, settings fields, the evaluator and a checked `folder-suggestions.toml.example`. `helm-platform` gets drive media classification. `helm-api` gets queries, commands, results and schema snapshots. `helm-testkit` gets a seeded scenario generator and fixtures.
- **Apps:** `helm-cli` gets the `suggestions` subcommand, `--suggestions-store`, the dev-fixtures `--today` flag and product-loop tests. `helm-desktop` gets store resolution with `HELM_FOLDER_SUGGESTIONS_FILE`, a trace toggle, picker rows and filter, the Settings section and generated TS. `helm-tui` gets store attachment, picker and settings rows, and PTY acceptance.
- **Docs and config:** `docs/user-guide.md` (privacy), `docs/running-helm.md`, `settings.toml.example`, desktop and TUI `.env.example`, `docs/tc-migration.md` (Helm-specific deviation) and FAVORITES.md status. Gate evidence goes under `design/workspace-refresh/evidence/folder-suggestions/`.
- **Dependencies:** 8b `workspace-favorites-navigation` and order 9 `workspace-tui-redesign` must complete and sync. The extra dependency is the measurement gate, which must pass before the default is flipped on. F2 (`favorites-quick-access`) consumes Suggested by reference. No new crate dependency: std time, the existing toml/serde stack, 8b's lock primitive and the existing name-glob matcher are enough.
- Planning product e2e: `notApplicable`. These are planning artifacts only; implementation is pending.

## Non-goals

- Suggestions for remote folders (saved connections, SFTP) or for virtual and archive routes.
- Suggestions for files.
- Following renamed folders (F7).
- Syncing or exporting suggestions across devices, or including them in favorites import/export (F9).
- Learning that reorders saved favorites.
- A visit log. The opt-in measurement trace is a separate developer toggle, not product storage.
- Changing 8b's session-recent accounting or its 200-entry list.
- Specifying F2's quick menu layout.

## Decision record

This change is recorded as ADR-0130 (docs/adr/0130-learned-folders-live-in-a-separate-core-owned-decayed-store.md) and ADR-0131 (docs/adr/0131-a-learned-feature-default-is-bound-to-a-pre-registered-gate.md).
