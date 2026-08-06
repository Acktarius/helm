## Context

Slice 7-i (`phase-7-i-config-surface`, archived 2026-08-05) built this slice's entire backing
surface and deliberately shipped no desktop chrome. What already exists, reviewed and headless-proven:

- `Query::Commands { query }` — every command with `id`, `title`, `category`, **all** its live
  chords, and its args schema. This is the keymap list *and* its text filter.
- `Command::RebindKey { chord, command }` → `QueryResult::KeymapRebound { displaced }`, the command
  ids that chord no longer reaches. The field is a `Vec` because one binding can shadow several
  longer sequences that start with it.
- `Command::UnbindKey`, `Command::ResetKeymap { chord: Option<String> }` (absent = reset all).
- Four typed rebind refusals: unparseable chord, unknown command id, a command whose arguments a
  bare chord cannot supply, and a chord shadowed by an already-bound shorter prefix.
- `Query::Settings` / `Command::UpdateSettings` — one optional member per field (ADR-0048).
- `file.delete_permanent` answering a typed `ConfirmationRequired` naming the target (ADR-0058).
- Theme selection by `data-theme`, applied before first render (ADR-0049).

Constraints that shape everything below: **ADR-0017** (core decides, the shell renders), the
**bridge-purity guard** (`bridge.rs` forwards and decides nothing; its test asserts exactly two
`helm_core::handle_` occurrences and forbids path/sort/filter/case work there), and **P2** — the
capabilities are already headless-proven, so what is unproven here is that a *person* can reach them.

## Goals / Non-Goals

**Goals:**

- Every capability slice 7-i shipped is reachable from the desktop window.
- The three things that are actively broken on the desktop become correct: the theme is
  unreachable (F23), `Shift+Del` is dead, and rebinds refuse.
- A control the UI shows is a control that works — no field that appears to save and then doesn't.

**Non-Goals:**

- **All V2-a chrome** — F3 viewer window, Ctrl+Q quick-view overlay, Alt+F7 find-results panel,
  Ctrl+M multi-rename dialog, connection-manager UI. Different slice, different release.
- Theme *authoring* — the four shipped themes stay the four shipped themes.
- Any new core capability, command or setting. Where this slice touches core it is to close a gap
  7-i created, never to add surface.
  **Carve-out (recorded after review):** `ui.settings_open` is the one exception, and it is
  mechanism, not capability. ADR-0051 already established the pattern — `palette.open`,
  `nav.history_list`, and `panel.drive_menu` are registered no-op entry points the shell opens an
  overlay after, purely so a chord and the palette can reach the same shell chrome through one id
  rather than the frontend inventing a second, un-driveable command surface. `ui.settings_open`
  is a fourth instance of that exact ADR-0051 shape (`NoArgs`, no workspace mutation, no default
  binding), needed for the same reason: the Config UI overlay must be reachable from the palette,
  and there is no existing command id that already means "open Settings." Recording the addition
  only in a code comment (`command::catalog`'s doc comment on the id, `workspace::commands`'s
  module doc) left this Non-Goal and what shipped saying opposite things; this paragraph is that
  correction.
- A clipboard write for `file.copy_path`. `Query::CursorPath` has no reader and the handler
  discards the path — real, filed, and copy-path's gap rather than the Config UI's. Adopt it only
  as a deliberate decision.

## Decisions

### D1 — One modal overlay with a left section list

Sections: Appearance, Keymap, Tools, General. Native `<dialog>` + `showModal()`, dismissal through
`closeShellDialog`, pure logic split into a `.ts` sibling with unit tests — the pattern all four
shipping overlays follow, and the split is what makes them testable given `vitest` runs
`environment: "node"`.

*Alternatives rejected:* a separate settings window (new window lifecycle the shell does not have —
V2-a territory); a flat single column (the keymap list is long enough to bury the theme picker).

### D2 — Chord capture does not route through `ChordResolver`

`overlays/suppress.ts` exists precisely because feeding the resolver while a dialog is open mutates
its pending-prefix state even when the outcome is discarded. Capture reads the raw key event and
transcribes it with `keys/chord.ts`, which is deliberately free of command ids — the frontend must
not learn what a chord *means*.

So while the editor is armed a keystroke is transcribed, **not** resolved and **not** executed.
Reusing the resolver "just for the parsing" is the specific mistake this decision forbids.

*Open for implementation, to be decided explicitly rather than by accident:* which keys cannot be
captured (`Escape` must close the editor or an armed field is a trap, and every further exclusion is
a chord the user can then never bind from the GUI), and whether multi-key sequences are captured or
only single chords — capturing only single chords is a defensible first cut, silently truncating a
sequence the user typed is not.

### D3 — `shouldSuppressChords` gains a `settingsOpen` member

Every overlay is listed in that helper; omitting one is the exact bug it was written to make
visible without a DOM. An ad-hoc early return in `main.tsx` would reintroduce it.

### D4 — The displaced set is rendered inline

`KeymapRebound.displaced` is the whole reason the command answers at all. Showing only success
throws away the one piece of information a user needs after moving a binding.

### D5 — Config-error reasons ride a bridge-local sibling struct

`QueueStatus` is a bridge-local struct (not `helm-api`) carrying `queue_dir` / `queue_error` /
`writes_available` — the only channel by which a shell diagnostic reaches the frontend today. The
other three reasons (settings, session, keymap) are Rust-side accessors plus stderr.

These are **shell facts** — which file *this process* resolved, and why it failed — not core domain
state. So: a sibling bridge struct carrying all four, with one more `#[tauri::command]`.

*Alternatives rejected:* extending `QueueStatus` (cheapest, and wrong by name — a settings parse
error is not queue status, and that struct is read on a polling path); a `helm-api` query (most
"correct" on paper, but `helm-api` is snapshot-guarded and adding a variant for a desktop
diagnostic is scope creep on a reviewed contract).

The bridge-purity guard stays untouchable either way: the bridge forwards these, it does not decide
them.

### D6 — Persisting sort and visibility fixes restore, not creation

ADR-0059 decided configured `[panel]` defaults apply to tabs being *created*, never retroactively
to a restored one, so a live settings change never resorts a tab the user has open. That stands.

The bug is different: `TabSession` persists neither value, so a restored tab has nothing to restore
*from* and resets to the table default. A Config UI control for these would work once and then
appear broken on the user's second run — worse than not shipping the control.

### D7 — The delete confirmation is rendered, not implemented

Core already owns the policy and answers a typed refusal naming the target. The frontend renders a
prompt and re-issues with `confirmed: true`. `ConflictCard` and `NamePrompt` are the precedents;
this is a third instance of a shipping pattern. A frontend-local confirmation policy would violate
ADR-0017 and would be a second implementation of a guarantee that already has one.

### D8 — Proven window-driven, not headless

The capabilities are already headless-proven by 7-i; what is unproven is reachability. A
`HELM_UI_AUTORUN=config-ui` mode follows the `intro` / `overlays` / `locations-menu` / `theme-cycle`
precedent, plus Playwright coverage against the real WebKitGTK webview.

## Risks / Trade-offs

- **Chord capture is the only genuinely new interaction in this slice** → keep it in a pure,
  unit-tested transcription function; the DOM half should be thin enough to be obvious.
- **A settings form that writes one field at a time can drift from `Query::Settings`** → re-query
  after each write rather than trusting local state, so the UI can never claim a value core rejected.
- **The keymap list is long** (68 commands) → it is filtered by the same `query` field
  `Query::Commands` already takes; no client-side search to drift from the server's.
- **`TabSession` is a persisted schema** → adding fields must keep an existing session file loading,
  the same additive discipline ADR-0047 set for settings.
- **Playwright is a real-window suite and slow** → cover the paths that would have caught the three
  live bugs (theme unreachable, `Shift+Del` dead, rebind refused), not every form field.

## Migration Plan

No data migration. `TabSession` gains optional fields that take defaults when absent, so an existing
session file keeps loading and simply has nothing to restore for them until it is next written.

The user-visible change is additive — a new overlay and a prompt where a key previously did nothing.
Nothing that works today stops working.

## Open Questions

Two, both recorded in the brainstorm decisions and deliberately left to implementation rather than
guessed here: the excluded-keys list for capture, and single-chord versus multi-key-sequence
capture. Both are small decisions that should be made explicitly and stated, because each one
silently removes a chord the user could otherwise bind.
