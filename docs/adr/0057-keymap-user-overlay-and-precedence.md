# 0057. Keymap overrides live in `keymap.toml`; precedence is default → preset → variant → user

- **Status**: Accepted
- **Date**: 2026-08-05
- **Area**: helm-core (keymap)
- **Related**: openspec/changes/phase-7-i-config-surface/, ADR-0009, ADR-0047, ADR-0048

## Context

`ARCHITECTURE.md` §7.2 promises "everything is rebindable" and a vanilla-TC preset overlay, but
before this change every production caller loaded the compile-time `default.toml` map and no
rebind command existed. P3 already mechanically enforces the shipped TC map via a CI snapshot; any
user-customization design has to add real freedom without weakening that guardrail, and it has to
survive `settings.toml`/`keymap.toml` being hand-editable files a user can break.

## Decision

- User overrides persist in their own `keymap.toml` at the platform data directory, reusing the
  existing `[[binding]]` loader rather than folding bindings into `settings.toml`'s schema — a
  keymap is list-shaped data the crate already parses; settings are scalar preferences.
- Layer order is `default → preset → terminal variant → user`, composed through the existing
  `Keymap::layered`, each later layer winning ties. The user layer is applied last so a user
  binding always beats a preset or variant binding for the same chord.
- Overrides are stored as overrides — a `UserOverrides` document holding only what the user
  touched — never a flattened copy of the effective map. `Keymap::layered`'s result deliberately
  carries no mask set and cannot round-trip back into a `keymap.toml`; only `UserOverrides` can be
  saved, enforced by a distinct type (`UserOverrides::from_document` is crate-private) rather than
  by convention. This is what keeps a chord the user never touched following the shipped default
  (or preset) when that layer later changes, and what makes "reset to default" mean something.
- The shipped `default.toml` stays the only snapshot-guarded map. User overlays are never
  snapshotted, so P3 remains mechanically enforced while users get full freedom; `Ctrl+H` (the one
  new default binding this change adds) went through the snapshot as its own reviewed diff, not a
  side effect.
- An unbind is a persisted `[[unbind]]` entry, recorded as a masked chord — distinct from a chord
  the document simply never mentions — so a chord the user explicitly unbound stays unbound across
  a restart instead of reverting to whatever a lower layer supplies.
- Within one document, an unbind wins over a conflicting binding for the exact same chord
  sequence. A user can name the same chord in both sections (most easily by rebinding, then later
  unbinding, since each command edits its own section); that conflict is normalized at load, not
  left for `layered` to resolve implicitly. The binding is dropped and the mask kept, so the
  on-disk document round-trips without the ambiguity reappearing.

## Alternatives considered

- **One combined config file for settings and keybindings** — rejected: a smaller directory
  listing buys nothing and costs a second `[[binding]]`-shaped parser embedded in the settings
  schema.
- **Write the flattened effective map to disk** — rejected: loses the distinction between "I chose
  this" and "this is the default" — a later change to the shipped map would never reach a user who
  had ever opened the editor, and "reset to default" would have nothing to reset to.
- **Snapshot the effective (post-layering) map** — rejected: every legitimate user override would
  fail CI, which defeats the point of customization.
- **Within-document conflict: let the binding win, or reject the document as an error** — both
  rejected. Binding-wins is what happened before this rule existed and is silent: the user's later
  edit (the unbind) would quietly do nothing. Refusing the whole document as a typed error costs
  the user every other override in the file over one two-line conflict — a chord that still fires
  a disabled command is the failure that acts on files; a chord that does nothing is obvious and
  one edit away from repair.

## Consequences

### Positive
- A user binding always wins, and an unbind is a real, persisted "no" rather than a silent
  no-op or a fragile absence.
- `default.toml` stays under the same CI snapshot P3 already relies on; nothing about
  customization requires loosening it.
- `helm-cli keymap list` is generated from the keymap actually in effect, so the reference cannot
  drift from the bindings it documents.

### Negative
- A malformed `keymap.toml` or `settings.toml` skips its layer rather than aborting startup
  (matching the settings-store precedent, ADR-0047) — recovery (`keymap reset`) must remain
  reachable through the same constructor every other subcommand uses even when the file it exists
  to repair is broken, which is why the store's `at`/`open_default` never read the file at
  construction.
- Composing a workspace-scoped answer (e.g. what a rebind displaces) must read only the stores
  that workspace was actually given, never fall back to an ambient platform `settings.toml` —
  `KeymapSources`'s two entry points are deliberately distinct (one for startup callers with
  nothing to inject, one for callers answering about specific already-resolved stores) so a
  workspace with no settings store attached cannot silently answer from the developer's own
  machine.

### Neutral
- `CoreError::KeymapChord`'s `binding` field is reused (with the same name) for a bad `[[unbind]]`
  entry's position; a bad first `[[unbind]]` reports "binding 1", which is off but not misleading
  once the section is known.

## References

- Change: `openspec/changes/phase-7-i-config-surface/`
- Spec: `openspec/changes/phase-7-i-config-surface/specs/keymap-customization/spec.md`
