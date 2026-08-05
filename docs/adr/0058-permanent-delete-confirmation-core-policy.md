# 0058. Permanent-delete confirmation is a core policy, not a frontend courtesy

- **Status**: Accepted
- **Date**: 2026-08-05
- **Area**: helm-core / helm-api / apps/helm-cli
- **Related**: openspec/changes/phase-7-i-config-surface/, ADR-0017, ADR-0048

## Context

`Shift+Delete` (`file.delete_permanent`) was silent and final: no confirmation, in any frontend,
before an unrecoverable delete. ADR-0017 already settled where a cross-frontend guarantee like this
has to live — core decides, the shell renders — so a confirmation that existed only as a desktop
dialog would not be a guarantee `helm-cli` or `helm-tui` could honour or a test could exercise.

## Decision

- `file.delete_permanent` gains a `confirmed: bool` argument, defaulting to unconfirmed. While
  `[safety] confirm_permanent_delete` is on, an unconfirmed call is refused with a typed
  `ConfirmationRequired` error naming the target(s), and nothing is deleted; a call carrying
  `confirmed: true` proceeds through the same queued job path as before. `file.trash` is
  unaffected — trash is recoverable, so it does not gate on this policy.
- The setting defaults **on**: a silent, final delete is the riskier default, and the safer one is
  the one that asks.
- The handler resolves the chosen paths first (`chosen_paths()?`, the same guard every other
  file-op handler uses) and only then checks confirmation, so `NothingChosen` still wins when
  nothing is selected at all, confirmed or not.
- `DeletePermanentArgs` deliberately deserializes from JSON `null` (and `{}`) as unconfirmed, not
  as a parse failure. The shipped `Shift+Delete` chord carries no fixed arguments, so it dispatches
  `null`; a type that refused `null` would break the keymap binding itself and make the command
  unrebindable (`Registry::validate_args` deserializes against the concrete argument type to prove
  a chord stays rebindable). Confirmation is not a keymap concept — no chord ever carries
  `{"confirmed": true}` — so `null`/`{}` always means unconfirmed, and only an explicit
  wire-level re-dispatch with `{"confirmed": true}` can confirm.
- `helm-cli delete` gets a `--yes` flag mirroring the same guarantee for scripts.

## Alternatives considered

- **Per-frontend confirmation dialogs** — rejected: three implementations of one guarantee, none
  of them testable through `helm-cli`, and nothing stopping them from drifting apart.
- **Refuse `null` args for a command that now takes a real argument** — rejected: it would fail
  the shipped `Shift+Delete` binding itself, since the loader and dispatch path both admit `null`
  args for chords with none specified; the fix belongs in the argument type's `Deserialize`, not in
  the loader.

## Consequences

### Positive
- One implementation of the guarantee, exercised by `helm-core`'s own dispatch tests and reachable
  identically from every frontend that goes through the registry.
- The refusal is typed and actionable (names the target), not a silent no-op — a script that hits
  it learns exactly what to add.

### Negative
- **`helm-cli delete`'s gate is setting-blind.** `run_delete_queued` refuses on `!yes`
  unconditionally and never consults `[safety] confirm_permanent_delete` — it hand-constructs the
  refusal and never dispatches `file.delete_permanent` at all, because the one-shot queue path
  (`QueueSession`) has no settings store to consult by construction (`Commands::Delete` carries
  only `QueueArgs`, not a settings-store flag). That is a second, frontend-local implementation of
  the guarantee this ADR otherwise centralizes in core. Accepted because the CLI scenario the spec
  names is worded unconditionally and is satisfied exactly as built, and the setting-honouring
  surface still exists (`helm-cli workspace` → `exec file.delete_permanent`); closing it properly
  would mean threading a settings-store flag onto `Commands::Delete`, deferred rather than done
  under this change.
- **The confirmation flag is not bound to the target it named.** The handler re-resolves
  `chosen_paths()` at confirm time rather than pinning the paths the `ConfirmationRequired` refusal
  named, so a selection change between the refusal and the re-issued confirmed call deletes
  whatever is chosen *then*, not necessarily what was named in the prompt. This matches the
  approved design, which specifies a bare `confirmed` flag rather than an echoed target list.
- `helm-tui` attaches no settings store of its own for `[safety]`/`[panel]`/`[keymap]` at the start
  of this change; that gap was closed in the same change (`ShellState::open` now resolves and
  threads a settings store the same way `helm-desktop` and `helm-cli` do), but is recorded here
  because a TUI that never attached one would have made `confirm_permanent_delete = false`
  silently unhonourable and left no way to confirm a permanent delete from inside the TUI at all.

### Neutral
- `file.trash`'s handler is byte-identical; its snapshot and bindings are untouched.

## References

- Change: `openspec/changes/phase-7-i-config-surface/`
- Spec: `openspec/changes/phase-7-i-config-surface/specs/os-trash/spec.md`
