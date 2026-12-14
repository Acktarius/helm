## ADDED Requirements

### Requirement: External VCS quick-actions setting (`vcs.quick_actions`)
The versioned settings store SHALL carry an optional boolean `vcs.quick_actions` under `[vcs]` that defaults to `true` when absent. It SHALL be added additively within schema version 1 with no migration: older settings files load with `vcs.quick_actions = true`, and readers unaware of the key ignore it without error. `vcs.quick_actions` SHALL be independent of `vcs.git` and `vcs.svn` (turning `vcs.quick_actions` off disables external VCS GUI quick-action detection and launches without affecting CLI status views, and keeping `vcs.git`/`vcs.svn` off does not prevent Tortoise quick actions when `vcs.quick_actions` is `true`).

The desktop and terminal Settings UI SHALL present it in **Settings → Version control** with plain-language wording (**Quick VCS actions** — "Show Commit, Update/Pull, Push, and Show Log actions for installed external Git and SVN tools such as TortoiseGit and TortoiseSVN. Applies immediately."), a **Reset to default** action, and Settings search keywords (`vcs.quick_actions`, `tortoise`, `commit`, `pull`, `push`, `update`, `history`, `log`). `helm-cli settings get/set vcs.quick_actions` SHALL support `--json` and `--dry-run`, and `docs/agent-settings-guide.md` and `crates/helm-core/settings.toml.example` SHALL document it.

#### Scenario: Absent `vcs.quick_actions` defaults to true and round-trips
- **WHEN** Helm loads a v1 `settings.toml` that omits `vcs.quick_actions`
- **THEN** `vcs.quick_actions` loads as `true`, and saving `vcs.quick_actions = false` persists and reloads as `false` without altering `vcs.git` or `vcs.svn`

#### Scenario: CLI dry-run previews toggling `vcs.quick_actions` without writing
- **WHEN** `helm-cli settings set vcs.quick_actions false --dry-run --json` runs
- **THEN** it prints `{"field":"vcs.quick_actions","before":true,"value":false,"dry_run":true}` and leaves `settings.toml` untouched
