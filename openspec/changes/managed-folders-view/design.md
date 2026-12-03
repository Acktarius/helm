## Decisions

The view is a windowed list over the core report, like other bounded lists (P1): the frontend holds a window, never the full inventory, and sizes may arrive later. Actions are commands in the shared registry (`managed.open`, `managed.pin`, `managed.unpin`, `managed.plan`, `managed.apply`, `managed.restore`), so desktop, TUI and CLI behave the same. Apply always shows the plan first with totals and blocked reasons, and needs confirmation. Settings edits go through the core loader so the UI cannot save an invalid file.
