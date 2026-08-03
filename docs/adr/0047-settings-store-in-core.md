# 0047. Settings live in helm-core as a versioned TOML store

- **Status**: Accepted
- **Date**: 2026-08-02
- **Area**: helm-core / helm-platform
- **Related**: openspec/changes/archive/2026-08-02-phase-7-ux-polish/, ADR-0040, ADR-0048

## Context

Phase 7 needs persisted user preferences (theme, first-run flag) and the
config UI in a later phase needs somewhere to put keymap and editor settings.
Before this change the only persisted TOML was `connections.toml`; the desktop
webview had no store at all. P2 requires anything user-facing to be drivable
headless.

## Decision

- A `settings` module in `helm-core` owns `settings.toml` at
  `helm-platform`'s `data_dir()`, with an injectable path so tests and both
  frontends share one implementation.
- `version = 1` at the top level. Malformed TOML or an unknown version fails
  fast with an error naming the key; a **missing file is not an error** (first
  run means defaults); **missing fields take defaults**, so v2 fields are
  additive rather than a migration.
- Saves are atomic — temp sibling plus rename — so a crash leaves the old or
  the new file, never a partial one.
- The schema lives in a doc comment next to the loader, per AGENTS.md §3.

## Alternatives considered

- **`localStorage` in the webview** — rejected: fails P2 (not drivable
  headless), splits config into two homes, and the config-UI phase would have
  to migrate out of it.
- **Reject a file with no `version` key** — rejected: a hand-written stub is a
  reasonable thing for a user to create; it reads as the current schema.

## Consequences

### Positive
- `helm-cli settings [set]` and the desktop share one store and one validator.
- Later config work adds fields, not migrations.

### Negative
- Startup gains one local query before first paint (see ADR-0049).
- Two running instances do not observe each other's writes; accepted while the
  desktop is single-instance.

### Neutral
- Follows `connections.rs` (ADR-0040) rather than inventing a second pattern.
- `save` does not `fsync` before rename, matching that precedent — a
  power-loss window remains, and the spec only claims crash-safety.

## References

- Archive: `openspec/changes/archive/2026-08-02-phase-7-ux-polish/`
- Spec: `openspec/specs/settings-store/spec.md`
