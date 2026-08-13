## Why

The current `helm-tui` proves dual-pane browsing and core file operations, but it
still lacks the shell feedback and controls needed for daily work over SSH. V2-c
starts by filling that shared foundation so later viewer, search, and connection
surfaces can use one stable layout, focus model, and terminal theme projection.

## What Changes

- Add a live Ctrl+F quick-filter editor for the active TUI pane, backed by the
  existing core filter command and bounded listing queries.
- Project Helm's persisted system, dark, light, and Night Helm settings onto
  semantic terminal roles, with terminal-default system colors and non-color
  state cues.
- Make the TUI responsive: dual panes at 80 columns and wider, active-pane-only
  below 80, and a safe minimum-size fallback.
- Add an always-visible queue progress strip and a full-screen job panel with
  pause, ordinary resume, recovered resume, cancel, conflict resolution, and
  bounded failure details.
- Register a data-driven job-panel entry command and bind F2 in the terminal
  keymap variant only.
- Add a real-binary pseudo-terminal product loop that asserts filtered rows,
  queue state transitions, and durable copy effects.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `helm-tui`: add the quick-filter, theme, responsive layout, progress strip,
  full job panel, invalidation, and terminal product-loop requirements.
- `keymap`: add the terminal-only F2 binding while preserving the base Total
  Commander map and existing terminal bindings.
- `command-registry`: add the stable `queue.panel_open` UI entry-point command
  used by the TUI shell.

## Impact

The main implementation is in `apps/helm-tui`, with a small shared-contract
addition in the core command catalog and terminal keymap data. Existing
`helm-api` job, settings, command, query, and event shapes are reused; no API
schema or dependency change is planned. Tests, snapshots, TUI operating docs,
and the OpenSpec `helm-tui`, `keymap`, and `command-registry` capabilities change
with the code. Desktop behavior and base keybindings remain unchanged.

## Decision record

This change is recorded as ADR-0071
(`docs/adr/0071-tui-shell-state-is-query-backed-presentation.md`).
