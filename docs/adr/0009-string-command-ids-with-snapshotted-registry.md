# 0009. Commands are string-identified; the registry snapshot makes P3 a CI gate

- **Status**: Accepted
- **Date**: 2026-07-26
- **Area**: helm-core / command registry, keymap
- **Related**: openspec/changes/archive/2026-07-26-phase-2a-core-ui-state/, ADR-0002

## Context

Everything a user can do must be a named command (`ARCHITECTURE.md` §7), invoked by keymaps, menus
and the command palette alike. Total Commander's surface implies roughly a hundred commands by
MVP. Separately, **P3** declares the TC keymap a compatibility contract — but a contract stated
only in prose drifts the moment someone edits a binding, and nothing fails.

## Decision

Identify commands by **stable string id** in a core registry (`nav.parent`, `panel.switch`), each
carrying a human title, a category, a **typed argument schema** derived with `schemars`, and a
default binding. Keymaps are TOML data binding chords to those ids. Dispatch validates arguments
against the registered schema before any handler runs; an id whose handler is absent fails closed
with `CommandNotWired` rather than silently succeeding.

**Snapshot the registry in CI** — ids, argument schemas, and every chord each command is bound at,
generated from the *loaded keymap* rather than the catalog's display field. Changing or removing
any of them fails the build until the snapshot is deliberately updated, which is precisely the
moment a genuine deviation must gain a row in `ARCHITECTURE.md` §7.2.

## Alternatives considered

- **A typed `Command` enum variant per command** — rejected. It would carry ~100 variants, make
  every new command a breaking API edit, and still need a parallel metadata table for the palette.
  Decisively: a keymap TOML file can only hold a *string*, which must be parsed into the enum
  anyway — so the enum pays the cost of both models while keeping the weaknesses of each.
- **Fully stringly-typed `execute(id, json)` with no schemas** — rejected: discards the mechanical
  guard ADR-0002 established and turns argument mistakes into runtime errors.
- **Chosen — string ids with typed, schema'd arguments, and a snapshotted registry.**

## Consequences

### Positive
- **P3 becomes mechanically enforced rather than aspirational.** This is what earns the choice;
  the ergonomics are secondary.
- The registry is generic over its dispatch context, so handlers attach without editing the
  catalog — which let the catalog ship complete while its handlers were still being built, with no
  stub anywhere.
- Snapshotting argument schemas closes a hole the API schema snapshot cannot: `CommandInfo`'s
  schema field is `serde_json::Value`, so the wire snapshot pins only "arbitrary JSON", and a
  command's argument type could otherwise change silently.

### Negative
- Command ids are now a frozen contract; renaming one is a snapshot break.
- The snapshot must exclude titles and categories, which churn cosmetically. A noisy snapshot gets
  rubber-stamped, which would defeat the gate — so the exclusion is a requirement, not a taste.

### Neutral
- Chord parsing lives in exactly one place, shared by the TOML loader and the catalog's binding
  strings, so the two cannot diverge.

## References

- Archive: `openspec/changes/archive/2026-07-26-phase-2a-core-ui-state/`
- Specs: `openspec/specs/command-registry/`, `openspec/specs/keymap/`,
  `openspec/specs/ci-reliability/`
- [ARCHITECTURE.md](../ARCHITECTURE.md) §7
