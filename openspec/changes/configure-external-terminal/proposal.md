## Why

On Windows without Windows Terminal, both F9 and Command Dock handoff try to start a missing wt.exe. Users can choose their editor in Settings and need the same control over the external terminal.

## What Changes

- Open Command Prompt by default on Windows.
- Add an external terminal executable preference to Tools. Honor it on the next launch.

## Capabilities

### Modified Capabilities

- `open-terminal` — resolve the saved program before environment and platform defaults.
- `settings-store` — persist the external terminal independently of the dock shell.

## Impact

Affects the platform launcher, workspace settings, desktop, TUI and CLI.
