# 0048. One `UpdateSettings` command with optional fields

- **Status**: Accepted
- **Date**: 2026-08-02
- **Area**: helm-api
- **Related**: openspec/changes/archive/2026-08-02-phase-7-ux-polish/, ADR-0047

## Context

Settings need a mutation path over `helm-api`, which is insta-snapshot-guarded:
every enum variant added is a deliberate, reviewed contract change. The config
UI will add more fields (keymap preset, editor, viewer) in a later phase, and
whatever shape lands now decides how expensive each of those is.

## Decision

- One `Command::UpdateSettings` variant whose fields are all `Option`, plus one
  `Query::Settings`. A new setting is a new optional member — no new variant,
  no snapshot churn beyond the field itself.
- `theme` crosses the wire as a plain `String`, not the `ThemeChoice` enum, so
  an invalid value survives deserialization and earns a typed domain refusal
  (`SettingsUnknownTheme`) instead of a transport-level parse error.
- The update is all-or-nothing: a command carrying one invalid field writes
  none of its fields.

## Alternatives considered

- **Per-field commands** (`SetTheme`, `DismissFirstRun`, …) — rejected: one new
  snapshot variant per setting, forever.
- **Stringly `SetSetting { key, value }`** — rejected: smuggles the schema past
  both the type system and the snapshot gate, which is the gate's whole point.

## Consequences

### Positive
- Config-UI fields are additive; the wire stays fully typed.
- Invalid input produces an actionable error naming the key, over any transport.

### Negative
- Callers must know that omitting a field means "leave unchanged" rather than
  "clear it"; there is no way to express a reset through this command.

### Neutral
- Both `helm-cli` and the desktop bridge drive the same variant, so the CLI is
  a real client of the contract rather than a side door.

## References

- Archive: `openspec/changes/archive/2026-08-02-phase-7-ux-polish/`
- Spec: `openspec/specs/frontend-api/spec.md`
