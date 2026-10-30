# 0125. Key bindings carry validated favorite arguments

- **Status**: Accepted
- **Date**: 2026-10-30
- **Area**: Core keymap, command registry and frontend API
- **Related**: [ADR-0057](0057-keymap-user-overlay-and-precedence.md), [ADR-0119](0119-favorites-use-stable-typed-identity-and-serialized-v2-transactions.md), [ADR-0120](0120-core-owns-bounded-folder-navigation-and-captured-intents.md)

## Context

Users coming from Total Commander expect a key of their own for a saved folder.
The keymap already layers default, preset, terminal and user bindings, and Help,
Settings, reset and the TUI all read that one composition. A second place to
store keys, or a command per favorite, would split that truth or make the
registry depend on user data.

## Decision

Keep `keymap.toml` the only source of key truth and let a binding carry
arguments. A command declares which argument shape is binding-safe; today only
`hotlist.go` with exactly `{ id }` qualifies. Names, paths, modes and pane or
tab IDs are refused because they do not survive renames or restarts. Rebinding
validates the shape, a modifier or function-key chord, and the favorite's
existence before writing. The loader keeps arguments opaque, so keymap
composition never depends on the favorites store loading.

Removing a favorite never edits the keymap. Its chord stays bound and fails with
a typed favorite-not-found error instead of opening the picker or reviving a
lower layer; Undo restores the same ID and reconnects the chord. GUI rebinding
shows a read-only conflict preview over the desktop and terminal compositions
before confirmation. Listings keep every chord and add per-chord details; picker
hints use argument-free chords only.

## Alternatives considered

- **Shortcuts stored in `hotlist.toml`** create a second key source that
  layering, reset, Help and the terminal would not see.
- **Synthetic `hotlist.go.<id>` commands** make the registry data-dependent and
  destabilize catalog snapshots and Help's unique-ID contract.
- **Global slot chords such as Ctrl+Alt+1…9** reserve a chord family for everyone.
- **Deleting bindings with their favorite** needs two-store atomicity, defeats
  Undo and edits user config by surprise.

## Consequences

### Positive

One keymap serves desktop, TUI and `helm-cli`; renaming a favorite or undoing
its removal keeps its shortcut working. A missing target is reported,
never silently rerouted.

### Negative

A stale binding stays in `keymap.toml` until the user removes or resets it. New
binding-safe commands must declare their argument shape and validation.

### Neutral

The TOML format and the favorites store schema (v2) are unchanged. `RebindKey`
gains a serde-defaulted `args`, so older clients keep their behavior; new
listing and preview variants need a matching core.

## References

- [Archived change and evidence](../../openspec/changes/archive/2026-10-30-favorites-quick-access/proposal.md)
- [Keymap customization contract](../../openspec/specs/keymap-customization/spec.md)
- [Command registry contract](../../openspec/specs/command-registry/spec.md)
- [Evidence](../../design/workspace-refresh/evidence/favorites-quick-access/README.md)
