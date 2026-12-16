## MODIFIED Requirements

### Requirement: Per-type retention and opt-in auto-pruning rules

Users SHALL be able to configure lifetime retention and opt-in two-stage automatic pruning (`auto_quarantine`, `auto_purge`) either per kind or per root, with per-root settings overriding kind defaults only within the configured policy ceiling. This retention-based pruning SHALL remain off by default, SHALL always pass through Quarantine before permanent deletion, and SHALL never bypass pins, active sessions, open-file checks, dirty Git worktree checks, or `policy.never_touch`. Developer Storage SHALL require independent authorization and proof of disposable data for direct removal. It SHALL NOT reinterpret a legacy plan, shorten retention, purge quarantine or assign an expiry to an unleased folder.

#### Scenario: Per-type auto-quarantine applies to expired caches

- **WHEN** a user enables `auto_quarantine` for kind `tmp` (1 day) and a scheduled check runs after a closed `tmp` folder expires
- **THEN** Helm moves the expired folder into Quarantine and records it for the startup notice without deleting it permanently

#### Scenario: Pinned or active folder is never auto-pruned

- **WHEN** `auto_quarantine` and `auto_purge` are enabled on a root or kind and a folder is pinned or belongs to an open session
- **THEN** Helm skips the folder and reports the protection reason

#### Scenario: Upgrade with old settings

- **WHEN** an existing user has automatic purge enabled without the prerequisites for effective cleanup
- **THEN** Helm reports the missing prerequisites without authorizing direct deletion or changing legacy settings
