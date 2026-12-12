## Context
The folder menu already validates a folder token. The toolbar dispatches commands against the active pane. Creating a junction and packing both use selected targets and the opposite pane.

## Goals / Non-Goals
Keep folder actions reachable at every listing height. Expose existing commands without new core operations, shortcuts or preferences.

## Decisions
Share the Tools popover layout, keyboard navigation and dismissal with Files. Use registry titles and bindings, with a Windows-only junction preset for the existing link prompt. Keep the general link action available. Reuse the background menu capture from each pane entry point.

## Risks / Trade-offs
Extra toolbar width requires checking compact layouts. A stale folder must fail existing validation. A junction preset must never silently select another kind.
