# 0078. Hotlist favorites use a separate immediate-write store

- **Status**: Accepted; identity and writer synchronization amended by [ADR-0119](0119-favorites-use-stable-typed-identity-and-serialized-v2-transactions.md); machine-local observations added by [ADR-0138](0138-favorite-observations-live-in-a-machine-local-sidecar.md)
- **Date**: 2026-08-16
- **Area**: core persistence / interactive shells / directory hotlist
- **Related**: openspec/changes/archive/2026-08-16-persist-hotlist/, ADR-0047, ADR-0053, ADR-0060

## Context

Directory favorites previously lived only inside one `Workspace`, so closing Helm discarded them. Favorites are durable user data shared across sessions, while `session.toml` describes transient pane and tab state. Combining them would make a favorite depend on session flush timing and would let separate session files produce different hotlists.

## Decision

Store the ordered directory hotlist in a core-owned, versioned `data_dir()/hotlist.toml`, separate from session and settings data. Every interactive shell attaches the same store policy, with an injectable full-path override for machine-local configuration and tests. `hotlist.add` reloads the latest complete file, updates the name in place or appends it, atomically replaces the file, and only then replaces live workspace state. A load or save failure returns a typed error and must not claim an in-memory success.

ADR-0138 adds a separate machine-local sibling for recorded identity and health. Those observations do not change favorite metadata revisions and are excluded from favorite sharing.

## Alternatives considered

- **Persist inside `session.toml`** — rejected because favorites are global user data, not pane-session state, and must remain stable across separate session files.
- **Persist inside `settings.toml`** — rejected because ordered user entries are data, not typed application preferences, and have different mutation and validation rules.
- **Save the workspace's in-memory list without reloading** — rejected because a long-running shell could erase an entry written later by another process.
- **Add cross-process locking or synchronization** — deferred; atomic replacement prevents partial files, while truly simultaneous writers retain Helm's existing single-writer configuration assumption.

## Consequences

### Positive

- Favorites survive desktop restarts and remain independent from session restoration.
- CLI, desktop, and TUI share one validated schema and path policy.
- A failed write leaves both the prior file and live hotlist unchanged.
- Reload-before-upsert reduces stale overwrites between sequential shell processes.

### Negative

- Simultaneous writers are not serialized; the last atomic replacement wins.
- Shells must isolate one more machine-local path in tests and surface one more configuration diagnostic.

### Neutral

- The store is one-shot, immediate-write data rather than a monitored or periodically refreshed service.
- TUI attaches the shared store but still has no hotlist picker.

## References

- Archive: openspec/changes/archive/2026-08-16-persist-hotlist/
- Schema example: crates/helm-core/hotlist.toml.example
- Promoted store requirement: openspec/specs/hotlist-store/spec.md
