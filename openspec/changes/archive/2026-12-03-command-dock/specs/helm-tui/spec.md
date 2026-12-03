## ADDED Requirements

### Requirement: The TUI renders the command dock from core state
The TUI SHALL render a one-line dock above its footer, with the pane folder
prompt, per-tab draft and mode chip, driven by the same `cmdline.*` commands and
queries as the desktop. Ctrl+O (terminal variant) SHALL focus it. Enter SHALL
submit, with the same two-step destructive confirmation as the desktop. Esc
SHALL return to the pane keeping the draft. Captured output SHALL open a bounded
full-screen output view that renders core output windows and closes with Esc.
From an empty dock, F3 SHALL reopen the latest retained run for that tab.
The output view SHALL support reading beyond the right edge and stopping a live
captured command with F8 or Ctrl+C. Tab SHALL cycle completions, and the
history chooser SHALL recall an entry for editing before submission.
Shift+Enter, where the terminal distinguishes it, or the Commands palette entry
SHALL suspend the TUI, run the line interactively on the real terminal in the
pane folder, and restore the TUI afterwards.

#### Scenario: Browse and enter a command in a six-row terminal
- **WHEN** the terminal is 24 columns wide and six rows tall
- **THEN** browsing preserves the pane body height, Ctrl+O reveals the command field, and Esc restores the browsing layout

#### Scenario: Revisit a running command
- **WHEN** the user leaves captured output with Esc, returns to that tab's empty dock and presses F3
- **THEN** the same run's output is visible and the user can stop the run from the keyboard

#### Scenario: TUI runs a line and shows output
- **WHEN** the real TUI binary focuses the dock with Ctrl+O, types a line that prints `hello`, and presses Enter
- **THEN** the output view shows `hello` with the exit status, and Esc returns to the pane with the dock still showing the prompt
