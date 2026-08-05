## Context

Phase 7's Config UI bullet covers a keymap editor with a TC-preset overlay,
themes, and editor/viewer settings. This slice builds everything except the GUI,
so the desktop overlay in 7-ii projects core state instead of owning behavior.

The ground is unusually well prepared, and two ADRs were written anticipating
this work:

- **ADR-0047** — `settings.toml` at `data_dir()`, `version = 1`, missing file
  means defaults, **missing fields take defaults** so v2 fields are additive
  rather than a migration. Atomic saves. Schema documented next to the loader.
- **ADR-0048** — one `Command::UpdateSettings` whose fields are all `Option`,
  plus `Query::Settings`. A new setting is a new optional member, not a new
  snapshot variant. Values that can be invalid (`theme`) cross as `String` so
  they earn a typed domain refusal rather than a transport parse error.

Also already shipping and directly reusable: `Keymap::layered(base, variant)`
(`keymap/resolve.rs:70`), used today only for `terminal.toml`'s three bindings;
`helm_core::load_keymap` for arbitrary `[[binding]]` TOML with typed errors;
`Query::Commands` returning every command with **all** its live chords; and the
only chord parser in the crate, `keymap/chord.rs`.

Constraints that shape everything below: **P2** (every user-facing capability
drivable headless via `helm-cli`), **P3** (the TC keymap contract, mechanically
enforced by a CI snapshot of the default map), and **ADR-0017** (core decides,
the shell renders).

## Goals / Non-Goals

**Goals:**

- User-owned keybindings that survive restart, with a preset overlay, without
  weakening the snapshot that makes P3 enforceable.
- New settings fields that each change real behavior at a named call site.
- Complete `helm-cli` parity, so 7-ii's GUI is optional to exercise any of it.
- A product loop proven end to end through the real binary.

**Non-Goals:**

- The desktop Config UI overlay — slice 7-ii.
- Viewer line wrapping: core yields lines, wrapping is a render decision, so it
  would be a rendering concept in the wrong crate. If wanted, it is a 7-ii
  frontend preference.
- Function-key-bar visibility (no fn-bar exists; V2-b), the TUI config UI
  (V2-c), and any theme *authoring* UI — themes remain the four shipped choices.
- Any change to the desktop frontend, including `bridge.rs`.

## Decisions

### D1 — User overrides live in their own `keymap.toml`, not in `settings.toml`

Settings are scalar preferences; a keymap is a list of bindings in a format the
crate already parses. Folding bindings into the settings schema would mean a
second parser for `[[binding]]` data and would make hand-editing bindings a
scarier operation than hand-editing preferences.

*Alternative rejected:* one combined config file — smaller directory listing,
but it buys nothing and costs a parser.

### D2 — Precedence is `default → preset → terminal variant → user`

All four layers compose through the existing `Keymap::layered`. The user layer
is applied last so a user binding always beats a preset one. Storing overrides
rather than a flattened effective map preserves the answer to "what did I
actually change", which is what makes reset-to-default meaningful.

*Alternative rejected:* write the flattened effective map to disk — loses the
distinction between "I chose this" and "this is the default", so a later change
to the shipped map would never reach users who had ever opened the editor.

### D3 — The default map stays snapshot-guarded; user overlays are never in the snapshot

The CI snapshot guards `default.toml`. User overrides live in a different file
and are never snapshotted, so P3 stays mechanically enforced while users get
full freedom.

*Alternative rejected:* snapshot the effective map — every user override would
fail CI, which is nonsense.

### D4 — Rebinding onto an occupied chord succeeds and reports

`RebindKey` answers `QueryResult::KeymapRebound { displaced }`, naming the
command ids the chord no longer reaches. `handle_command` already returns
`Option<QueryResult>` for exactly this purpose (`SubmitJob` answers
`JobQueued`), so no new dispatch shape is needed.

Deliberately moving a binding is the common case; a refusal would make it a
two-step dance, and 7-ii can render the displacement inline.

*Alternatives rejected:* refuse on conflict (hostile to the common case);
displace silently (the user learns their old binding is gone by missing it).

### D5 — Chords and command ids cross the wire as `String`

Same reasoning ADR-0048 applied to `theme`: an invalid chord or an unknown
command id survives deserialization and earns a typed domain refusal
(`KeymapChord`, `KeymapUnknownCommand`) instead of a transport-level parse
error that names nothing useful.

### D6 — Every new setting ships with its consumer

| Field | Consumer |
|---|---|
| `[keymap] preset` | the keymap load path (D2) |
| `[tools] editor` | `resolve_editor_program()`, whose single call site is `workspace/edit.rs:56` |
| `[viewer] default_mode` | `ViewerOpenOptions.mode` at `view.open`, only when the command omits a mode |
| `[panel] show_hidden` | the new `ListingTable` predicate (D7) |
| `[panel] sort_key` / `sort_direction` | `session.set_sort(...)` at `Tab::new` (`workspace/tab.rs:73`) |
| `[safety] confirm_permanent_delete` | `file.delete_permanent` (D8) |

A persisted field nothing reads is a false capability, and the runtime-integrity
gate requires a named production caller for every claimed one.

`[viewer] default_mode` accepts `auto | text | hex` — deliberately narrower than
`ViewModeArg`, because `image` is a detection outcome, not a preference;
defaulting every file to image mode is meaningless.

### D7 — Hidden-entry visibility is a predicate composed with the existing filter

`ListingTable` gains a `show_hidden` predicate that composes with `set_filter` /
`clear_filter` rather than replacing it — quick-filtering while hidden files are
shown must keep working. Toggling emits `ListingUpdated` exactly as `set_sort`
and `set_filter` do, so the panel re-queries through the path it already uses.

The toggle binds `Ctrl+H`, which is TC-authentic. Per §7.1 that makes it an
*addition* needing no §7.2 deviation row — but it changes the guarded default
map, so the snapshot update is a reviewed line, never an `--accept-all`.

### D8 — Confirmation for permanent delete is a core policy, not a frontend courtesy

Per ADR-0017, core decides and the shell renders. `file.delete_permanent` gains
`confirmed: bool` (default `false`); while the setting is on, an unconfirmed
call returns a typed `ConfirmationRequired` refusal naming what would be
deleted, and the caller re-issues with `confirmed: true`.

The setting defaults **on**: today `Shift+Del` is silent and final, and the
safer default is the one that asks. `helm-cli delete --yes` is the scripted
path, so the guarantee stays headless-drivable rather than becoming a GUI-only
courtesy.

*Alternative rejected:* per-frontend confirmation dialogs — three
implementations of one guarantee, none of them testable through `helm-cli`.

### D9 — `file.copy_path` ships in this slice

`ARCHITECTURE.md` §7.2 already promises "copy path stays available as a palette
command with a rebindable key (`Ctrl+Shift+C` default)", but no such command is
in the catalog. `vanilla-tc` must restore `Ctrl+P` to something, so the preset
depends on it. It is a small command that closes a documented promise.

## Risks / Trade-offs

- **This slice carries two clusters** (keymap customization; settings and their
  consumers) → they are separable at a task-group boundary if the change proves
  unwieldy; the task list keeps that seam clean.
- **`Ctrl+H` touches the snapshot that makes P3 enforceable** → the snapshot
  update is its own reviewed task, not a side effect of another one.
- **Confirm-delete changes an existing command's contract**; scripts calling
  `file.delete_permanent` would start being refused → `helm-cli delete --yes`
  lands in the same change, and the refusal is typed and actionable rather than
  a silent no-op.
- **A malformed user `keymap.toml` could lock a user out of their bindings** →
  the loader fails loudly naming the offending chord, and `keymap reset` is
  reachable from the CLI without loading the user file.
- **Two running instances do not observe each other's writes** — the existing
  settings-store limitation (ADR-0047) now extends to keymaps. Accepted on the
  same terms; last writer wins, and neither file is corrupted because saves are
  atomic.

## Migration Plan

No data migration. Settings stays at `version = 1` and every new field is
optional with a default (ADR-0047), so an existing `settings.toml` keeps loading
untouched and gains the new behavior at its default value. A user with no
`keymap.toml` — every user today — is in the "no overrides" state by
construction.

The one behavioral change users will notice is D8's confirmation on
`Shift+Del`. It is opt-out via `[safety] confirm_permanent_delete = false`.

## Open Questions

None blocking. Two settled by the brainstorm and recorded here for the reviewer:
viewer wrapping is excluded as a render concern (Non-Goals), and `file.copy_path`
is in scope because the `vanilla-tc` preset cannot be coherent without it (D9).
