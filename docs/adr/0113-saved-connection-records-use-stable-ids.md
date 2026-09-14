# 0113. Saved connection identity is a stable record ID, not its nickname or endpoint

- **Status**: Accepted
- **Date**: 2026-09-14
- **Area**: helm-core connections store / helm-api / helm-cli / desktop connections manager
- **Related**: openspec/changes/archive/2026-09-14-workspace-network-connections/,
  ADR-0095, ADR-0112

## Context

Saved SMB/SFTP connections were keyed by their unique nickname, so renaming a
record was a delete-plus-create: the record's identity, its mount correlation and
its credential account all moved with the label. The browser slice (ADR-0112)
introduced a different, derived identity for endpoints it lists —
`ep:smb:{host}/{share}` and `ep:sftp:{user}@{host}:{port}` — computed from
host/share/account. Order 7 needed a saved-record manager with explicit edit,
rename and forget, and needed late results (a mount, a save, an attempt
completion) to address one record without accidentally addressing another.

## Decision

A saved connection is identified by a **stable opaque record ID** persisted in the
store, and that namespace is **distinct from endpoint identity**.

- The store is versioned (`CURRENT_VERSION = 1`). A new write carries the schema
  version; legacy nickname-keyed files stay readable and migrate atomically,
  writing a `.v1.bak` backup before the first replacement. Malformed or unknown
  schemas and duplicate IDs fail visibly without overwriting anything.
- Migration allocates an ID once per record and preserves names, SMB/SFTP
  endpoint fields, startup flags and credential account keys. A saved record may
  carry an optional pointer to an endpoint, but migrating a record MUST NOT change
  any `CatalogueRow.id`.
- Nicknames remain a **unique display label**, not identity. New create and
  update-by-ID commands reject a colliding name instead of silently overwriting;
  rename atomically changes only the addressed record's label and retains ID,
  endpoint, startup choice, mount identity and credentials. Deliberate aliases —
  two records naming the same endpoint — are supported.
- Legacy nickname-keyed save/upsert, connect and delete entry points remain
  compatibility routes resolved by unique name, so CLI scripts keep working; they
  are not used by the editor for implicit rename-overwrite.
- Forget removes only the addressed record plus its startup preference, keeping
  files, live mounts and keychain entries.
- Secrets never enter the store: credentials stay keyed by the existing
  protocol/account identity, outside TOML. Example schema and downgrade limits are
  documented beside the loader.

## Alternatives considered

- **Keep name as identity** — rejected: rename and any late update can then target
  a different record than the one the user edited.
- **Endpoint-only identity** — rejected: two deliberately distinct saved entries
  (aliases, different startup preferences) must coexist for the same endpoint, and
  endpoint identity is derived, so it cannot address a record that names an
  endpoint it has not reached.
- **Frontend-side identity mapping** — rejected: CLI, TUI and desktop would
  disagree about what a record is, which P2 forbids.
- **One-shot silent rewrite of the legacy file** — rejected: an interrupted
  conversion would lose records with no recoverable original.
- **Chosen** — versioned store, opaque IDs, atomic migration with backup, labels
  unique but non-identifying, legacy name routes retained as compatibility.

## Consequences

### Positive
- Rename, edit and forget are safe, addressable operations; aliases are explicit.
- Late completions (mounts, saves, attempts) can name exactly one record.
- Endpoint-derived catalogue rows and saved preferences stay independent.
- Legacy files and legacy CLI flows keep working; a failed first conversion leaves
  the original intact and recoverable.

### Negative
- Two identity namespaces (record ID vs endpoint ID) must be kept distinct in wire
  types, tests and docs — the confusion is a real review hazard.
- Downgrade is restore-the-backup with documented loss of post-migration edits,
  not a silent rewrite.
- The old nickname upsert semantics survive as a legacy surface, so both paths
  need coverage until they are retired.

### Neutral
- ID generation reuses existing facilities; no dependency was added.
- Wire compatibility kept `nickname` routes alongside new ID-addressed commands.

## References

- Archive: openspec/changes/archive/2026-09-14-workspace-network-connections/
- Promoted specs: openspec/specs/connection-manager/spec.md,
  openspec/specs/frontend-api/spec.md, openspec/specs/helm-cli-ls/spec.md,
  openspec/specs/desktop-connections/spec.md
- Evidence: design/workspace-refresh/evidence/workspace-network-connections/
