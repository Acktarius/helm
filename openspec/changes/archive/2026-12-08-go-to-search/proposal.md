## Why

Roadmap R2 ("One fast Go to search") is mostly shipped as the Ctrl+D *Favorites & folders* search, but it forgets every visited folder when Helm exits, hides loosely typed matches whenever anything matches directly, and cannot reach saved servers unless they were saved as favorites. The folder-suggestions gate (ADR-0131) already measured that durable recency alone needs about 3.5× fewer keystrokes per jump than session-only recents, so the biggest remaining gain is to remember recents across restarts.

## What Changes

- **Durable recent folders.** Recent folders are kept across restarts in a separate, core-owned file (`recent-folders.toml`): folder path and order only, at most 200, locked and merged writes so several Helm processes share one list. Only folders that pass the learned-folders eligibility rules (local fixed volumes; network/removable only when their existing switches are on; user exclusions) are saved; the in-memory list keeps today's scope. On by default through the existing `navigation.record_recent_folders` switch. Clear recent and turning the switch off delete the file and report the outcome. A damaged file is moved aside and a newer-version file is left untouched; browsing never blocks. **BREAKING** (behavioral): recents are now written to disk, replacing the rule that they never are.
- **Loose matching always appears.** Letters typed in order with gaps match even when other results match directly, ranked below exact, prefix and substring matches, with matches that start at word starts ahead of other loose matches. Destination mode stays direct-match only.
- **Saved connections are searchable.** A non-empty folder query also matches saved SFTP/SMB connections by nickname, host or share, from cached data only; choosing one opens the connection's root through the shared folder activation (connecting only then). Rows carry an additive connection observation so desktop and TUI can label them.
- **Settings and docs.** The Config UI states that recent folders are kept on this device and lists the recent-folders store in diagnostics; user guide, agent settings guide and roadmap (R2 delivered) are updated; a new ADR records durable recents.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `folder-navigation`: recents persist across restarts with eligibility, merge, clear and recovery rules; ranking always includes loose matches below direct ones; saved connections become a folder-query source.
- `desktop-config-ui`: the recent-folders setting describes on-device persistence and its store appears in Config diagnostics.

## Impact

- `crates/helm-core`: new durable recent-folders store and writer (reusing `store_lock`, `atomic_file` and the suggestions eligibility classification), workspace startup seeding and visit promotion, folder-search ranking classes, saved-connection candidates, `folders.recent_clear` outcome, settings transition for `record_recent_folders`.
- `crates/helm-api`: additive `connection` field on `FolderSearchRow`, clear-recent outcome shape if extended; schema/API snapshots.
- `apps/helm-cli`: folder search and recent-clear output; product-loop tests across process restarts.
- `apps/helm-desktop` (picker badge, Config UI description and diagnostics) and `apps/helm-tui` (picker badge).
- Docs: `docs/user-guide.md`, `docs/agent-settings-guide.md`, `docs/roadmap.md`, new ADR in `docs/adr/`.
- No new dependencies. The folder-suggestions gate record must reproduce unchanged.

## Decision record

[ADR-0184](../../../../docs/adr/0184-recent-folders-persist-in-a-separate-merged-store.md): recent folders persist in a separate, cross-process merged store, and loose matches always rank below direct ones.
