## Why

`ARCHITECTURE.md` §7.2 states that "everything is rebindable" and names a
vanilla-TC overlay as a supported preset. Neither is true: every production
caller loads the compile-time `include_str!("default.toml")` map, no user keymap
file is read anywhere, and no rebind command exists in the 67-id catalog. In the
same gap sit `ui.theme_cycle` — registered with no default binding, so no desktop
window input can reach it (finding F23) — and the editor/viewer preferences
Phase 7 promises, which have no persisted home at all.

This slice builds the configuration surface headless, so the desktop Config UI
(slice 7-ii) is a projection of core state rather than the place the behavior
lives. That ordering is what P2 requires and what Phases 5 and 6 already did.

## What Changes

- **User keymap overlay.** A `keymap.toml` at `helm-platform`'s `data_dir()`,
  layered over the shipped map through the existing `Keymap::layered`. Order is
  `default → preset → terminal variant → user`, so a user binding always wins. A
  missing file means "no overrides"; a malformed one fails loudly with the
  loader's existing typed errors.
- **Two presets**, shipped as data files: `helm-default` (the current map, with
  Helm's two documented §7.2 deviations) and `vanilla-tc` (restores `Ctrl+F` and
  `Ctrl+P` to their Total Commander meanings). The choice persists in settings.
- **Rebinding commands**: `RebindKey`, `UnbindKey`, `ResetKeymap`. Binding an
  occupied chord succeeds and reports what it displaced rather than refusing —
  moving a binding is the common case, and a refusal would make it a two-step
  dance.
- **New command `file.copy_path`.** §7.2 already promises it exists, and
  `vanilla-tc` needs a target to restore `Ctrl+P` to. Without it the preset is
  incoherent.
- **New command `panel.toggle_hidden`**, bound `Ctrl+H`. TC-authentic, so it is a
  §7.1 *addition* rather than a deviation — but it changes the snapshot-guarded
  default map, so both the snapshot and the §7.1 table get a deliberate update.
- **New settings fields, each shipped with its consumer** — a persisted field
  nothing reads is a false capability: `[keymap] preset`; `[tools] editor`
  (consulted before `$VISUAL`/`$EDITOR`); `[viewer] default_mode`;
  `[panel] show_hidden`, `sort_key`, `sort_direction`;
  `[safety] confirm_permanent_delete`.
- **BREAKING (behavioral): `Shift+Del` stops being silent.**
  `file.delete_permanent` gains a `confirmed` argument; with
  `[safety] confirm_permanent_delete` on — the default, because a silent and
  final delete is the riskier one — an unconfirmed call returns a typed
  refusal instead of deleting. `helm-cli delete --yes` is the scripted path.
- **`helm-cli` parity for all of it**: `keymap list|set|unset|reset|preset`,
  `settings set` for the new fields, `delete --yes`. `keymap list` doubles as the
  registry-generated keymap reference Phase 7's docs bullet asks for.
- Settings stays at `version = 1` — ADR-0047 made absent fields take defaults
  precisely so additions are not migrations.

## Capabilities

### New Capabilities

- `keymap-customization`: user-owned keymap overrides — the overlay file and its
  precedence, preset selection, the rebind/unbind/reset commands and their
  conflict reporting, persistence across restart, and the `helm-cli` surface that
  drives all of it headless.

### Modified Capabilities

- `keymap`: chord resolution gains a user overlay layered last, above the
  terminal variant; the default map gains `Ctrl+H` → `panel.toggle_hidden`.
- `settings-store`: the v1 schema gains `[keymap]`, `[tools]`, `[viewer]`,
  `[panel]`, and `[safety]` fields, all optional and all defaulted.
- `command-registry`: `file.copy_path` and `panel.toggle_hidden` become
  registered commands.
- `listing-engine`: the listing view gains a hidden-entry predicate composed
  with — not replacing — the existing substring filter.
- `workspace-session`: a newly created tab adopts the configured default sort.
- `external-editor`: editor resolution consults the configured program before
  `$VISUAL` and `$EDITOR`.
- `internal-viewer`: `view.open` adopts the configured default mode when the
  command supplies none.
- `os-trash`: `file.delete_permanent` requires explicit confirmation while the
  safety setting is on.

## Impact

- **`helm-core`** — new user-keymap load path and preset data files; `settings.rs`
  schema additions; a `show_hidden` predicate in `ListingTable`; default sort at
  tab construction; confirmation policy on permanent delete; three new command
  variants in dispatch; two new catalog entries.
- **`helm-api`** — `RebindKey` / `UnbindKey` / `ResetKeymap` commands, a
  `KeymapRebound` result carrying displaced bindings, new `UpdateSettings`
  optional fields, and new error kinds for chord/command/confirmation refusals.
  The public-schema snapshot changes deliberately.
- **`helm-platform`** — `resolve_editor_program` takes the configured override.
- **`apps/helm-cli`** — a `keymap` subcommand family, new `settings set` fields,
  and `delete --yes`.
- **Snapshots and docs** — the keymap default-bindings snapshot (`Ctrl+H`), the
  `helm-api` schema snapshot, the §7.1 table in `docs/ARCHITECTURE.md`, and ADRs
  for the overlay-precedence and confirmation-policy decisions.
- **Not touched**: the desktop frontend. The Config UI is slice 7-ii; the
  bridge-purity tests stay green because nothing above `bridge.rs` changes.

## Decision record

- ADR-0057 — Keymap user overlay and precedence (`default → preset → variant → user`;
  overrides stored as overrides, never a flattened map; `[[unbind]]` masks persist and win
  within a document; the shipped map stays snapshot-guarded so P3 remains enforceable)
- ADR-0058 — Permanent-delete confirmation is a core policy (ADR-0017), defaulting on, with an
  argument type that deserializes from JSON `null` so the shipped `Shift+Delete` chord still
  dispatches
- ADR-0059 — Configured defaults are applied at construction, not retroactively (settings store
  attached before the initial tabs are built; `set_settings_store` stays side-effect-free so a
  live settings change never resorts an open tab, and a restored tab keeps its saved view)
- ADR-0047 / ADR-0048 — relied on unchanged: settings stay `version = 1` with absent fields
  taking defaults, and one `UpdateSettings` variant with optional fields absorbed all five new
  sections without a new snapshot-guarded variant
- ADR-0051 — extended in spirit: `file.copy_path` is the UI-entry-point shape (the command owns
  the "is there a cursor entry" decision; the path text is read through `Query::CursorPath`)
