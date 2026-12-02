## ADDED Requirements

### Requirement: The TUI renders the command dock from core state
The TUI SHALL render a one-line dock above its footer, with the pane folder
prompt, per-tab draft and mode chip, driven by the same `cmdline.*` commands and
queries as the desktop. Ctrl+O (terminal variant) SHALL focus it. Enter SHALL
submit, with the same two-step destructive confirmation as the desktop. Esc
SHALL return to the pane keeping the draft. Captured output SHALL open a bounded
full-screen output view that renders core output windows and closes with Esc.
Shift+Enter, where the terminal distinguishes it, or the Commands palette entry
SHALL suspend the TUI, run the line interactively on the real terminal in the
pane folder, and restore the TUI afterwards.

#### Scenario: TUI runs a line and shows output
- **WHEN** the real TUI binary focuses the dock with Ctrl+O, types a line that prints `hello`, and presses Enter
- **THEN** the output view shows `hello` with the exit status, and Esc returns to the pane with the dock still showing the prompt
