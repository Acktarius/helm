## Context

`helm-tui` currently owns one in-process `Workspace`, queries bounded list
windows, resolves keys through the composed terminal keymap, and renders two
panes plus temporary prompt/error text. It can submit file jobs and resolve a
single conflict banner, but users cannot edit the active quick filter, inspect
or control the full queue, or receive the persisted Helm theme through a stable
terminal palette. `app.rs` already coordinates rendering, input modes, queries,
and command dispatch, so adding these surfaces without boundaries would make
later V2-c work harder to reason about.

The core and API already own every domain contract this slice needs:
`Command::SetFilter`, job control commands, `Query::Jobs`/`Job`/`JobErrors`,
invalidation-shaped events, settings, and the command registry. The design must
reuse those paths, keep payloads bounded, preserve the terminal keymap layer,
and remain useful through plain SSH terminals with limited color and geometry.

## Goals / Non-Goals

**Goals:**

- Give the TUI a focused shell state model that later V2-c surfaces can extend.
- Make active-pane quick filtering complete from the keyboard.
- Apply existing persisted themes through role-named terminal styles, including
  a terminal-default system mode and non-color state cues.
- Keep 80×24 dual-pane use strong while degrading predictably on narrower
  terminals.
- Make every queued job inspectable and controllable without leaving the TUI.
- Prove all wiring through core commands/queries and a real-binary
  pseudo-terminal loop with domain-side-effect assertions.

**Non-Goals:**

- Viewer, quick view, find results, connection management, palette, hotlist,
  history, final static packaging, or the complete V2-c SSH release gate.
- New API shapes, operation states, settings fields, theme choices, or external
  dependencies.
- A generic overlay/widget framework whose only evidence is possible future
  reuse.
- Terminal image protocols or V2-d visual-identity changes.

## Decisions

### Use explicit shell modes with small pure support modules

`App` remains the coordinator, while `UiMode` gains focused quick-filter and job
panel states. Only the active mode interprets local text/control keys. Pure
modules own responsive layout calculation, theme-role projection, queue
aggregation, and state-to-action rules.

This keeps prompt precedence visible and avoids both independent widgets with
duplicated focus/error state and a speculative generic overlay framework. It
also gives viewer/search/connections a known integration seam without claiming
their state shapes are identical.

### Keep core authoritative and frontend state presentational

Quick-filter edits dispatch `Command::SetFilter`, then re-query the active tab.
The TUI may keep input text, selection ids, scroll offsets, and cached render
snapshots, but it never owns authoritative filtered rows or job work. Job events
invalidate `Jobs` and the affected `Job`; `JobErrors` refresh only while visible.
Listing queries are not refreshed merely because a job event arrived.

This matches the desktop invalidation model and preserves the future socket
boundary. A missed event remains recoverable by querying current state.

### Project settings into terminal semantic roles

Add a `TuiTheme` value mapping every existing `ThemeChoice` to semantic roles.
System mode uses `Color::Reset` for terminal-controlled foreground/background.
Explicit themes use conservative ANSI/indexed approximations of the desktop's
role relationships. Rendering code asks for roles such as primary text,
directory, cursor, warning, error, and progress; it never chooses raw colors.

Every status also carries a text marker, label, border, or modifier so a
monochrome terminal preserves meaning. Settings/theme load failure falls back to
system roles and remains visible as an actionable shell error.

Hard-coded widget colors were rejected because they would duplicate the theme
decision and make later surfaces inconsistent. Forcing Helm colors in system
mode was rejected because SSH users already control terminal palettes.

### Use a deterministic responsive layout

The layout function takes terminal dimensions and shell mode and returns one of
four explicit shapes:

- dual pane at width 80 or greater;
- active pane only below width 80;
- full-screen jobs while the job panel is open;
- minimum-size message when no useful content region can be formed.

The quick-filter line and queue strip reserve rows before listing viewports are
calculated. No resulting listing query receives a zero row length. Keeping two
compressed panes below 80 columns was rejected because the file names and job
feedback become less useful than a single complete active pane.

### Make quick-filter commit and cancel meanings distinct

Ctrl+F opens input seeded from the active tab's committed filter. Each accepted
edit dispatches the new value live. Enter closes the editor but preserves the
last successful filter. Esc dispatches a clear and closes the editor. If an edit
fails, the core value remains authoritative, the editor stays open, and the
error is shown without pretending the rejected text applied.

### Add a terminal-only, data-driven F2 job-panel entry

Register `queue.panel_open` as a no-argument UI entry-point command that follows
the existing successful-no-op contract for frontend-owned surfaces. Add F2 only
to `terminal.toml`; do not alter `default.toml` or desktop behavior. The TUI
opens jobs only after core resolution returns this id, so a user override can
move or remove the chord.

F2 is a reliable named terminal key and is free in Helm's current default and
terminal maps. A locally intercepted key was rejected because it would bypass
the live keymap. Ctrl+J was rejected because terminals often report it as line
feed/Enter rather than a distinct modified chord.

### Derive queue presentation from bounded existing queries

The strip derives priority and aggregate progress from `Query::Jobs`. Its
priority is awaiting decision, failure/completed-with-errors, active aggregate,
idle, then writes-unavailable when no engine exists. Active jobs contribute;
terminal jobs do not. Unknown denominators render as indeterminate rather than
zero or complete.

The full-screen panel lists bounded job summaries. It loads a bounded
`JobErrors` window only for the selected job when details are visible. State
rules expose only valid controls: pause running, resume paused, use
`ResumeRecovered` only for an awaiting-resume recovery, cancel non-terminal,
and resolve parked conflicts with the existing decision commands. Successful
dispatch is followed by a state query; tests do not accept command return alone
as proof.

### Drive the product loop through the real binary

The committed acceptance helper runs `helm-tui` in a pseudo-terminal with an
isolated root, queue, and settings store. It feeds keys through the real
crossterm path, observes render state, and asserts core/filesystem outcomes:
filtering changes visible rows, a copy changes destination bytes, F2 exposes the
job, and at least one control or conflict transition changes queried job state.
The loop is encoded in Forge `e2e.json` and must finish green before the change
can close.

## Risks / Trade-offs

- **F2 may conflict with a user's terminal convention** → keep it in the
  terminal variant and honor user keymap overrides; never intercept it locally.
- **`app.rs` can still become a coordinator bottleneck** → move only pure
  theme/layout/queue rules into focused modules and keep domain logic in core.
- **Terminal colors vary by emulator and palette** → use terminal defaults in
  system mode, conservative indexed colors for explicit themes, and redundant
  non-color cues.
- **Fast job events can cause excessive querying** → coalesce presentation
  refreshes while preserving current-state re-query semantics; test work counts
  rather than wall-clock timing.
- **Pseudo-terminal tests can become timing-sensitive** → wait for observable
  render/state/file conditions, never fixed sleeps, and keep the loop serial.
- **Narrow layout hides one pane** → retain both panes in core and make Tab
  switch which complete pane is visible; never discard inactive-pane state.

## Migration Plan

No data migration or API version bump is required. Add the registry entry and
terminal binding first, then land the TUI projection and tests. Existing user
keymap overlays continue to compose after the terminal layer and can replace or
remove F2. Rollback consists of reverting the change; queue journals, settings,
and workspace data remain compatible because their formats do not change.

## Open Questions

None. Viewer/search/connection layout details are intentionally decided in their
own later V2-c changes after this shell foundation is in use.

