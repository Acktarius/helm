## Context
The desktop currently shows paragraphs for 25 rows at a time. Core owns the complete inventory and each decision. The approved preview is design/workspace-refresh/managed-folders-preview.html.

## Goals / Non-Goals
Make space comparison immediate and keep all folder actions reachable. Do not change scanning budgets, retention, safety, quarantine or permanent deletion.

## Decisions
Add an optional view to ManagedReportWindow. Filter paths and order matching references before paging. Compute the matching measured sum, unknown count, maximum and largest-three sum plus the independent reclaimable summary. Keep original traversal for callers without a view. Use path ties and put unknowns last both ways.
Use desktop theme tokens, a keyboard list, sortable column buttons, relative bars and an inspector. Keep the global review separate from pin/open and preserve plan IDs and confirmation. A filter never limits a plan. Reflow below desktop widths.

## Risks / Trade-offs
Sizes may be incomplete. Never call unknown values zero or imply quarantine frees space. Tie replies to the active request. Verify the shared schema, CLI workspace, TUI compatibility and desktop interactions.
