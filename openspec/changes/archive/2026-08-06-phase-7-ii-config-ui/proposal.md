## Why

Slice 7-i built Helm's entire configuration surface — user keybindings, seven settings fields,
two keymap presets, and a permanent-delete confirmation — at core and `helm-cli` only, explicitly
deferring the desktop projection to this slice. So today a desktop user cannot change a theme, see
a keybinding, rebind a chord, or reach any of the seven settings, and three of those capabilities
are worse than absent:

- **`ui.theme_cycle` has no keybinding and no picker** (finding F23, open since
  `phase-7-ux-polish`), so no desktop input can change the theme at all.
- **`Shift+Del` is dead in the GUI.** Slice 7-i made permanent delete refuse unless confirmed; the
  desktop has no dialog and no way to send `confirmed: true`. A user's only escape today is
  installing a CLI to unbreak a key in the GUI.
- **The rebind commands refuse on the desktop.** `set_user_keymap_store` has exactly one caller
  tree-wide, in `helm-cli`, so every desktop rebind answers a typed `KeymapIo` refusal.

This change is the projection, not new capability. Every command, setting and typed refusal it
surfaces already exists, is spec'd, is reviewed, and is drivable from a terminal.

## What Changes

- **A Config UI overlay** — one modal `<dialog>` with a left section list (Appearance, Keymap,
  Tools, General), following the four `.shell-overlay` components that already ship.
- **A theme picker** over the existing `data-theme` mechanism, closing F23.
- **A full keymap editor**: browse every command with its live chords and a text filter, capture a
  chord to rebind, render inline the command ids the new binding displaced, surface all four typed
  refusals (unparseable chord, unknown command, a command whose arguments a bare chord cannot
  supply, a chord shadowed by a bound shorter prefix), unbind, reset one or all, switch preset.
- **Settings forms** for the editor, viewer, panel and safety fields over `Command::UpdateSettings`.
- **The desktop attaches a `UserKeymapStore`**, reusing the keymap-path resolution the shell already
  has for composition. Without this the Keymap section cannot function.
- **A `Shift+Del` confirmation prompt** that renders core's typed `ConfirmationRequired` and
  re-issues with `confirmed: true` — the third instance of the `ConflictCard` / `NamePrompt` pattern.
- **Sort and hidden-file visibility persist per tab**, so a restored tab has something to restore
  from. This does **not** touch the creation path, which ADR-0059 settled.
- **The four shell config-error reasons reach the frontend** — queue, settings, session and keymap.
  Only the queue reason rides the wire today, so a user with a broken `settings.toml` currently
  gets silent defaults and no explanation.

## Capabilities

### New Capabilities

- `desktop-config-ui`: the Config UI overlay itself — its sections, the keymap editor's capture and
  conflict reporting, the settings forms, and the confirmation prompt for permanent delete.

### Modified Capabilities

- `desktop-overlays`: a fifth overlay joins the palette/hotlist/history/locations set, with the same
  dismissal and chord-suppression contract.
- `desktop-theming`: theme selection becomes reachable from the desktop window, not only headless.
- `desktop-shell`: the shell attaches a user keymap store, and surfaces its config-error reasons.
- `session-store`: a persisted tab records its sort and hidden-entry visibility.
- `shell-acceptance`: the Config UI gets an autorunnable window-driven smoke, and Playwright
  coverage.

## Impact

- **`apps/helm-desktop/frontend`** — a new overlay component plus its pure-logic sibling, the
  keymap capture path, settings forms, the confirmation prompt, and `shouldSuppressChords` gaining
  a `settingsOpen` member.
- **`apps/helm-desktop/src`** — `ShellState::open` attaches the keymap store; a bridge-local
  diagnostics struct carries the four config-error reasons; a new `HELM_UI_AUTORUN` mode.
- **`crates/helm-core`** — `TabSession` gains two persisted fields and the restore path applies
  them. No new command, setting or capability — except `ui.settings_open` (see `design.md`'s
  Non-Goals carve-out): a fourth ADR-0051 entry-point no-op, added because the Config UI overlay
  needs one id both a chord and the palette can open it through, and no existing command already
  means "open Settings." It is mechanism (routing a known-empty execute to a shell overlay), not a
  new capability — it mutates nothing and core's behavior for it is `Ok(())` unconditionally.
- **Not touched**: `helm-api` (no wire change — the diagnostics are shell facts, not core domain
  state), and the bridge-purity guard, which stays green because the bridge still only forwards.
- **Closes**: finding F23, and the four findings slice 7-i filed against the desktop —
  **resolved with evidence as F23, F33, F41, F43** (plus **F56**, filed against this slice and
  fixed in group 6). **F44** (`Query::CursorPath` has no production caller) was re-checked in
  closeout and **stays filed**: this slice's surface is settings, and the reader that finding wants
  is a headless `helm-cli` one, not a Config UI section — adopting it here would have satisfied the
  finding's letter while leaving P2 exactly as unmet.
- **Decision record**: **ADR-0060** — config-load failures are shown where the user already is
  (the statusbar), not only in the settings screen. The other decisions this slice made were
  applications of existing ADRs (0048 optional-field `UpdateSettings`, 0049 `data-theme`,
  0051 UI entry-point no-ops, 0055 Playwright-against-the-real-webview, 0057 keymap precedence,
  0058 delete confirmation as core policy, 0059 construction-time defaults — whose one open
  negative consequence task 2.1 closed).
