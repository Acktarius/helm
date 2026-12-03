## Why

Total Commander users rely on its bottom command line: type a shell command, run
it in the active folder, paste the cursor file with Ctrl+Enter, `cd` to move the
pane. Helm has nothing in that place. Ctrl+P is the palette and F9 opens a
separate terminal window. TC's version also has known weaknesses: a console
window flashes up and vanishes with the output, names with spaces break, there is
no exit status, and the history ignores which folder a command ran in. The
**Command Dock** keeps TC's muscle memory and fixes those weaknesses.

## What Changes

- New **Command Dock**: one slim row between the activity row and the F-key bar
  (desktop) or above the footer (TUI). It shows the active pane's folder as the
  prompt and keeps an unfinished line per tab.
- **Enter** runs the line through the resolved shell in the active pane's
  folder. Output is captured into a bounded **run drawer** with exit code,
  duration, Stop and Copy. Panes stay usable while a command runs.
  **Shift+Enter** hands the line to the external terminal (interactive
  programs).
- A standalone `cd <path>`, `cd ..`, `cd -` or a bare drive token (`x:`)
  navigates the active pane through the VFS instead of starting a process. This
  also works in remote and archive panes. Anything else is shell text.
- Shell execution needs a local folder. In non-local panes the dock keeps the
  draft and shows why it cannot run, without spawning anything.
- **Ctrl+Enter / Ctrl+Shift+Enter** insert the cursor item's name / full path,
  quoted for the resolved shell (PowerShell, cmd, POSIX sh). A `cmdline.insert_dir`
  command inserts the pane folder. The `vanilla-tc` preset binds it to Ctrl+P (TC's
  "copy path to command line").
- **History** persists locally, deduplicated and capped. Entries from the
  current folder are ranked first, each shows its last exit code, any row can be
  forgotten, and the whole history can be cleared. A line that starts with a
  space runs but is never stored.
- A small fixed list of **destructive command patterns** (recursive delete,
  format, `git reset --hard`, …) needs a second Enter. The message says the
  command runs outside Helm Undo.
- Tab completion draws argument candidates from the active pane's listing and
  first-word candidates from history.
- Typing `>` as the first character hands the rest of the line to the Ctrl+P
  palette. Helm commands stay in one palette.
- New typed settings: `[tools] shell` (with the `HELM_SHELL` environment
  fallback) and `[ui] command_dock` (row visibility).
- New wire surface: `cmdline.*` commands, run/output/history/completion
  queries, and an invalidation-shaped run event. API snapshots are bumped
  explicitly.
- New `helm-cli run` verb that executes a line headless and propagates the exit
  code.
- New default bindings: Ctrl+` (focus, desktop), Ctrl+O (focus, terminal
  variant), Ctrl+E (recall previous), Ctrl+Enter, Ctrl+Shift+Enter, Alt+F8
  (history popover, TC).

Non-goals: an embedded terminal emulator or PTY, a scripting or alias language,
a persistent background subshell, and running Helm registry commands from the
dock.

## Capabilities

### New Capabilities
- `command-dock`: Core behavior of the command line. Covers line classification
  (`cd`/drive vs shell), shell resolution and quoting, captured runs with bounded
  output, stop and exit status, the destructive-command confirmation, non-local
  refusal, history, completion, and the `helm-cli run` proof.

### Modified Capabilities
- `frontend-api`: New `cmdline.*` commands, queries and the run-updated event
  cross the wire, with an explicit snapshot bump.
- `command-registry`: The `cmdline.*` commands are registered with stable ids.
- `keymap`: New default and terminal-variant bindings, and the `vanilla-tc`
  preset maps Ctrl+P to inserting the pane folder.
- `settings-store`: `[tools] shell` and `[ui] command_dock` are typed persistent
  settings.
- `desktop-shell`: The desktop renders the dock row, suggestions popover and run
  drawer through the single command gateway.
- `helm-tui`: The TUI renders the same dock and output view from core state.

## Impact

- `crates/helm-platform`: new injectable shell-runner port (spawn with cwd,
  bounded capture, process-tree stop) with a production implementation and a
  Fake.
- `crates/helm-core`: new workspace module for classification, quoting, run
  state, history store, completion and the destructive guard. Also catalog
  entries and keymap data files.
- `crates/helm-api`: new Command/Query/Event variants, plus a snapshot bump.
- `apps/helm-desktop`: a new grid row (affects the minimum-window test), the
  dock, popover and drawer components, and the settings UI toggle.
- `apps/helm-tui`: the dock row and the output view.
- `apps/helm-cli`: the `run` verb.
- Docs: `docs/user-guide.md`, `docs/tc-migration.md`,
  `docs/ARCHITECTURE.md` §7 keymap rows, `.env.example` (`HELM_SHELL`).
- No new third-party dependency. Process-tree stop uses bindings
  `helm-platform` already has: `windows-sys` with `Win32_System_JobObjects` on
  Windows and `libc` process groups on POSIX.

## Decision record

[ADR-0161. Own command runs in the workspace](../../../../docs/adr/0161-own-command-runs-in-the-workspace.md)
