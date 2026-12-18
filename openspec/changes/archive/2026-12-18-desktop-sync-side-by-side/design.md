## Context

The desktop already receives paired observations, a classification and a proposed action in each bounded SyncWindow. The approved mockup pairs the panes around one action.

## Decisions

Use a single scrolling table with sticky roots. Reuse the pane formatters and theme. Present the received classification and action independently. Flag a newer destination even in content mode. Show missing metadata on an unreadable path as unknown. Use inline controls and keep the selected pair visible for inspection.

Keep 32-row queries and identify counts as page-local when paged. Allow a direct page jump. Totals for all pages come from the reviewed core preview only. Keep the table available during review so an edit invalidates approval. Keep explicit Compare for changed settings to avoid implicit rescans of large trees.

## Risks

A partial scan can suggest unsafe actions. Keep it read-only and explain recovery. Mirror, Trash and permanent deletion need distinct warnings. A replaced session must never apply a stale preview.
