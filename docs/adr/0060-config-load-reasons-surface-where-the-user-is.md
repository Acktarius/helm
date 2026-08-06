# 0060. Config-load failures are shown where the user already is, not only in the settings screen

- **Status**: Accepted
- **Date**: 2026-08-06
- **Area**: apps/helm-desktop (bridge + shell chrome)
- **Related**: openspec/changes/phase-7-ii-config-ui/, ADR-0048, ADR-0057, finding F33

## Context

The shell soft-fails on four independent config-load problems and keeps running with defaults: the
queue directory, `settings.toml`, `session.toml` and `keymap.toml`. Each failure is recorded as a
human-readable reason at `ShellState::open`.

Before this change only the queue's reason reached the frontend. The other three were Rust-side
accessors plus a line on stderr — which a desktop user never sees. The observable result was a
window that silently ignored the user's configuration: a malformed `keymap.toml` produced default
bindings with no explanation, and a malformed `settings.toml` produced the default theme with no
explanation. Soft-failing is right (a typo in a config file must not brick the app), but a
soft-failure nobody is told about is indistinguishable from the feature not working.

The Config UI made this decidable, because for the first time there was a settings screen the
reasons could plausibly live in.

## Decision

- **All four reasons cross one bridge command.** `ConfigDiagnostics` (`bridge.rs`) carries
  `queue_error`, `settings_error`, `session_error` and `keymap_error` as `Option<String>` on a
  single `#[tauri::command]`. One command, not four, and no new channel: the bridge stays a
  forwarder that derives, formats and decides nothing, which the existing bridge-purity guard
  continues to enforce.
- **The text shown is the reason core or the shell already produced.** The frontend never composes
  a generic "config failed" of its own. A reason that names the file and the parse problem is the
  whole value; replacing it with a friendly summary would discard it.
- **A reason appears where the user already is — the statusbar — not only in the settings screen.**
  This is the substance of the decision. The Config UI's General section lists all four in full,
  but a reason that only appears once someone opens a screen they had no reason to open is nearly
  as silent as no reason at all. The statusbar carries settings, session and keymap; the queue's
  reason is excluded there only because `QueueStatus` already renders it in the same strip, and
  showing it twice would be noise.
- **A healthy start shows nothing.** No empty "Errors:" box, no "config OK" affordance. The absence
  of chrome is the healthy state, so the presence of any is meaningful.

## Alternatives considered

- **General section only.** Rejected for the reason above: the user with a broken `keymap.toml` is
  the user least likely to go looking in a settings screen, because from their point of view
  nothing announced itself as broken.
- **A modal or toast at startup.** Rejected: these are soft failures the app has already recovered
  from, and a modal on every launch until the file is fixed punishes the user for a state the app
  has decided to tolerate. The statusbar is persistent without being obstructive, which matches the
  severity.
- **Four separate bridge commands, one per reason.** Rejected: four round trips and four places to
  forget to register a handler, for one logically atomic snapshot taken at open. (The registration
  hazard is real and was filed separately as F51.)
- **Fail hard on a malformed config instead.** Rejected — it contradicts the soft-fail contract the
  stores were built with, and would make a typo in `keymap.toml` unbootable.

## Consequences

### Positive
- A user whose config file is malformed is told so, in the window, in the shell's own words, with
  the file named.
- The precedent is explicit for the other shells: the reason surface belongs in ordinary chrome, and
  the settings screen is the detailed view rather than the only view.

### Negative
- The statusbar has a finite budget and this consumes some of it. Three reasons at once (settings,
  session and keymap all malformed) is a cramped strip — acceptable because that state is rare and
  loud-is-correct there, but the layout should be revisited if a fifth reason is ever added.
- The reasons are a snapshot taken at open. A file repaired while the app runs does not clear the
  message until the next launch, which is honest (the running app is still using defaults) but can
  read as staleness.

### Neutral
- Nothing here changes what is *stored*. This is purely about reporting a failure the stores already
  handled.

## References

- Change: `openspec/changes/phase-7-ii-config-ui/`
- Spec: `openspec/changes/phase-7-ii-config-ui/specs/desktop-shell/spec.md`, requirement
  "Config-load failures are reported to the frontend"
- Finding F33 (the gap this closes), F51 (the registration hazard the single-command shape shares
  with every other bridge command)
