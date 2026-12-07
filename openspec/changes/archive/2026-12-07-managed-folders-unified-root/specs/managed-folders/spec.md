## MODIFIED Requirements

### Requirement: Users enroll managed roots

Helm SHALL manage only folders under roots the user has configured. Built-in defaults SHALL enroll no root. Each root SHALL have a stable id and a mode, `observe` or `allocate`. A root SHALL accept either a single kind, a chosen subset of kinds, or all kinds (`kinds = ["all"]` or omitted kind filter), organizing multi-kind allocate roots into per-kind subfolders (`tmp/`, `scratch/`, `cache/`, `evidence/`, `worktree/`). Roots SHALL NOT overlap and SHALL NOT be a volume root. A root id without a path on the current machine SHALL be dormant.

#### Scenario: Nothing is managed by default

- **WHEN** Helm runs with no managed-folders configuration
- **THEN** the report lists no roots and no folders

#### Scenario: Unified root holds all types

- **WHEN** the user adds a managed root configured for all types (`--all-kinds`) in `allocate` mode
- **THEN** the root accepts every built-in and custom kind under its per-kind subfolders, and unset `sessions.root`, `sessions.caches`, and `sessions.scratch` automatically default to that root

#### Scenario: Root scoped to selected types

- **WHEN** the user configures a root with `kinds = ["tmp", "cache"]`
- **THEN** the root accepts `tmp` and `cache` allocations and refuses allocating unrelated kinds into it

#### Scenario: Overlapping roots

- **WHEN** one configured root lies inside another
- **THEN** the configuration is rejected with a message naming both roots, and nothing is reported

#### Scenario: Dormant root

- **WHEN** `managed.toml` names a root that `managed.local.toml` does not map on this machine
- **THEN** the report shows the root as dormant and the configuration is otherwise used

## ADDED Requirements

### Requirement: Per-type retention and opt-in auto-pruning rules

Users SHALL be able to configure lifetime retention and opt-in two-stage automatic pruning (`auto_quarantine`, `auto_purge`) either per kind or per root, with per-root settings overriding kind defaults only within the configured policy ceiling. Automatic pruning SHALL remain off by default, SHALL always pass through Quarantine before permanent deletion, and SHALL never bypass pins, active sessions, open-file checks, dirty Git worktree checks, or `policy.never_touch`.

#### Scenario: Per-type auto-quarantine applies to expired caches

- **WHEN** a user enables `auto_quarantine` for kind `tmp` (1 day) and a scheduled check runs after a closed `tmp` folder expires
- **THEN** Helm moves the expired folder into Quarantine and records it for the startup notice without deleting it permanently

#### Scenario: Pinned or active folder is never auto-pruned

- **WHEN** `auto_quarantine` and `auto_purge` are enabled on a root or kind and a folder is pinned or belongs to an open session
- **THEN** Helm skips the folder and reports the protection reason
