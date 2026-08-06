# 0059. Configured panel defaults apply at workspace construction, not retroactively

- **Status**: Accepted
- **Date**: 2026-08-05
- **Area**: helm-core (workspace)
- **Related**: openspec/changes/phase-7-i-config-surface/, ADR-0047

## Context

Phase 7 adds configured `[panel]` defaults (`show_hidden`, `sort_key`, `sort_direction`) that a
freshly created tab should adopt. Every production entry point used to build a workspace's initial
two tabs first (`Workspace::new`) and attach a settings store only afterward
(`set_settings_store`), so a user who configured a default and restarted never saw it applied to
the two panes that exist at startup — only tabs opened afterward (`tab.new`) picked it up.

## Decision

- New constructors — `Workspace::new_with_settings` / `new_with_drives_and_settings` /
  `new_with_clock_drives_and_settings` — take an `Option<SettingsStore>` and attach it **before**
  the initial two tabs are built, applying `apply_configured_panel_defaults` to each pane's
  session at open time through the same helper `tab.new` already uses.
- `Workspace::set_settings_store` itself stays exactly as non-retroactive as before: attaching a
  store to an already-running workspace must not silently resort or re-filter a tab the user
  already has open. A live settings change must not, by itself, resort a tab the user is looking
  at.
- A tab restored from the session store (`open_restored_tab`) does not call
  `apply_configured_panel_defaults` either — a restored tab keeps the sort/visibility it was saved
  with, which is a different, already-settled contract (workspace-session spec: "the configured
  defaults apply to tabs being created, not to tabs being restored").
- Every production caller (`helm-desktop`'s `ShellState::open`, `helm-tui`'s `ShellState::open`,
  `helm-cli`'s `open_workspace_pair_with_drives`/`open_settings_workspace`/`open_keymap_workspace`)
  resolves its settings store first and threads the same value into construction, rather than
  building bare and attaching second.

## Alternatives considered

- **Keep building bare and attaching via `set_settings_store` after construction, plus a one-time
  "apply defaults now" call** — rejected: this is what shipped before and is exactly the gap being
  closed; a second, ad hoc application path invites the same tabs-opened-afterward-only bug to
  recur at the next call site that forgets it.
- **Make `set_settings_store` itself retroactively apply configured defaults** — rejected: a
  settings change must not silently resort or re-filter a tab the user is already looking at. The
  spec's non-retroactivity clause and the construction-time clause protect two different moments
  (an already-open tab vs. a tab about to be created), and conflating them would violate the first
  to fix the second.

## Consequences

### Positive
- The two panes a user sees at startup honour their configured `show_hidden`/`sort_key`/
  `sort_direction` the same way any tab opened afterward does — one helper, one behavior, at every
  tab-creation site.
- `set_settings_store`'s non-retroactive contract stays intact and independently testable.

### Negative
- On the desktop, the structural fix only reaches the **first-ever** launch cleanly: from the
  second launch onward, `ShellState::open` takes the session-restore branch (`TabSession` exists),
  and `TabSession` persists neither sort nor `show_hidden` — so those restored panes don't keep a
  user's chosen view either, they simply reset to `Name`/`Asc` with hidden off, same as before this
  change. This is spec-legal (a restored tab keeps the state it was saved with, and nothing was
  saved) and the exclusion above is deliberate, but the residual gap — a configured default only
  visibly holds on one launch and on brand-new tabs — is worth naming rather than leaving
  implicit. A follow-up would persist sort/`show_hidden` in `TabSession`, or apply configured
  defaults to a restored tab that carries no saved value for that field.
  **Closed by `phase-7-ii-config-ui` task 2.1**: `TabSession` now persists `sort_key`,
  `sort_direction` and `show_hidden` (all optional, so a session file written before them still
  loads), so a restored pane keeps the view state it was saved with. The exclusion above still
  stands and is still deliberate — a restored tab keeps what it was saved with rather than adopting
  the configured default — but the residual gap this paragraph named is gone.
- Two nearly-identical `SettingsStore` values can end up constructed for one logical path (a
  caller resolves once for construction and again, separately, for keymap composition); harmless,
  but worth collapsing to one resolution if this area is touched again.

### Neutral
- `[tools] editor` and `[viewer] default_mode` are not creation-time concerns — both are re-read
  on every dispatch (`file.edit`'s and `view.open`'s handlers), so a user changing either setting
  in a running app sees the effect on the very next `F4`/`F3` without needing this construction-time
  mechanism at all. Only the `[panel]` defaults needed it, because a tab's sort/filter state is
  set once, at the moment its `ListingSession` is created.

## References

- Change: `openspec/changes/phase-7-i-config-surface/`
- Spec: `openspec/changes/phase-7-i-config-surface/specs/workspace-session/spec.md`
