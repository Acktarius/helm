## Decisions

The view is a windowed list over the core report, like other bounded lists (P1): the frontend holds a window, never the full inventory, and sizes may arrive later. Actions are commands in the shared registry (`managed.open`, `managed.pin`, `managed.unpin`, `managed.plan`, `managed.apply`, `managed.restore`), so desktop, TUI and CLI behave the same. Apply always shows the plan first with totals and blocked reasons, and needs confirmation. Settings edits go through the same core commands as `helm-cli managed config`, so the UI cannot save an invalid file and dry-run previews are identical. Labels, descriptions, allowed values and risk notes come from the core description records that `managed describe` returns; the frontend adds no wording of its own for settings. The guided flow's preview runs the read-only report against the chosen folder before saving, bounded like the view.

The guided type and retention apply to the location being added. Preview and save validate the same location policy. Existing location policies and the shared defaults by folder type keep their own values.

The interface shows the source file supplied by core. The `managed-exec-and-project-rules` change owns loading project rules from `.helm/managed.toml`.
