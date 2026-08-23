## Context

Helm already owns copy/move meaning in core: `file.copy` and `file.move` resolve the active tab's selected entries, or its cursor when the selection is empty, and submit work to the attached operation engine with the other pane's path as destination. The desktop has one workspace-wide `CoreCommandGateway` that serializes commands and an addressed operation that activates and verifies a rendered tab before mutation. `FilePanel` renders bounded virtual rows with opaque tab ids and stable view indexes, but has no file drag behavior.

V2 decision D12 commits in-app drag and drop and makes drag-out-to-OS best effort. D13 excludes drag-out guarantees and new core subsystems. The design must keep domain state in core, avoid path reconstruction in the renderer, and prove the result in the packaged Tauri WebKit process.

## Goals / Non-Goals

**Goals:**

- Copy or move the existing chosen set between current pane directories with a mouse drag.
- Keep source and destination identities stable across the asynchronous drop sequence.
- Reuse core selection, stale-enumeration, operation queue, conflict, and progress behavior.
- Give visible, token-based feedback for the valid destination and current Copy/Move effect.
- Prove durable filesystem and listing outcomes through the real product entry point.

**Non-Goals:**

- Dragging out to the operating system or accepting files dragged in from it.
- Dropping into a hovered child directory instead of the pane's current directory.
- Adding a new public API command, operation kind, queue path, or dependency.
- Replacing F5/F6 or creating a separate keyboard simulation of drag and drop.

## Decisions

### Native in-webview events carry only an internal marker

Rows use the platform's HTML drag lifecycle. The shell holds `{sourcePane, sourceTab, sourceIndex}` in memory, while `DataTransfer` contains only a Helm-internal MIME marker and `effectAllowed = "copyMove"`. No row name or display-form path crosses through browser drag data, so an external or forged payload cannot ask Helm to operate on a reconstructed filesystem path.

A custom pointer controller was rejected because it would need thresholds, capture, auto-scroll, click suppression, and extra cancellation state. A native Tauri drag-out API was rejected because this requirement is wholly inside one webview and D13 excludes an OS guarantee.

### One pane-level target, with a restrained state treatment

The opposite pane section is the destination regardless of which child is under the pointer. Its active directory receives the operation, matching F5/F6. A token-based background/border state and a short Copy/Move label identify the target and effect; there is no decorative animation, layout movement, or row-by-row highlight. The state clears on leave, drop, drag end, refusal, and failure. F5/F6 remain the accessible keyboard equivalent.

Nested-directory drops were rejected because existing copy/move commands intentionally target the other pane path. Supporting a hovered subdirectory would require a new destination-bearing core contract or a misleading navigation workaround.

### Drop commits through an atomic gateway unit

The gateway gains a focused transfer method rather than exposing its private raw sender. Within its existing exclusive queue it:

1. activates the captured source tab;
2. refreshes Workspace and verifies the source pane/tab plus the destination pane's captured active tab;
3. sends `cursor.to` for the captured source view index and rendered listing generation;
4. sends `file.copy` or `file.move`; and
5. returns an explicit executed/stale outcome so the shell can use its ordinary post-command refresh and error path.

No independent shell command can interleave with these steps. A changed listing generation is refused by core before cursor placement or job submission, even when the old index remains valid. A tab change cancels instead of redirecting the transfer.

A new `TransferBetweenTabs` API command was rejected because it would duplicate the existing selection and destination rules, grow API/CLI snapshots, and create a second file-operation contract.

### `cursor.to` gains an optional generation precondition

`CursorToArgs` adds optional `generation`. When present, core compares it with the active listing generation before resolving the index and returns a typed error containing expected and actual values on mismatch. When absent, the command preserves its existing index-only contract for CLI, TUI, pointer-click, and saved scripts. The field and error remain plain serializable data and the public schema snapshot records them.

Rejecting only out-of-range indexes was insufficient: a reorder can keep the index valid while changing the row it names. Passing a row display name was rejected because it is not provider-safe identity and would encourage path reconstruction in the renderer. A new drag-specific transfer API remains unnecessary; the general index command owns the precondition.

### Existing selection semantics remain exact

The drop places the cursor but does not rewrite selection. If any rows are selected, core operates on that chosen set; if selection is empty, it operates on the dragged row under the newly placed cursor. This is exactly the rule F5/F6 use. In particular, dragging an unselected row while another selection exists still operates on the visible selected set; the UI does not silently clear hidden or off-window selections.

Default and Ctrl mean copy. Shift means move. If both Ctrl and Shift are held, Ctrl wins. The modifier is read at drop time and drives both `dropEffect`/label and the command.

## Risks / Trade-offs

- **WebKit drag events differ from Chromium helpers** → Keep event decisions pure, use stable DOM hooks, and prove the exact packaged WebKit flow rather than relying only on synthetic unit events.
- **A long drag can outlive its row or tab** → Capture opaque identities, view index, and rendered generation; confirm both tabs inside the gateway and require the generation before job submission.
- **Selection precedence may surprise a user dragging an unselected row** → Match the existing, documented chosen-set rule and keep selected rows visibly marked; do not invent a second selection policy for mouse input.
- **Drag feedback can obscure dense rows** → Mark the pane as a whole with existing semantic tokens and a compact label; avoid overlays across row content or motion that shifts layout.
- **A job can still conflict or fail after submission** → Reuse the existing queue strip, conflict card, and shell error surface; drag state is never the job-status source of truth.

## Migration Plan

This is additive frontend wiring plus a backward-compatible optional command precondition. Ship the API/core check, schema snapshot, event hooks, gateway unit, styles, and packaged-WebKit test together. Rollback removes the optional field/check and frontend wiring without changing persisted data. Existing index-only `cursor.to` and F5/F6 behavior remain available throughout.

## Open Questions

None for this change. OS drag-out stays a separate timeboxed platform investigation and cannot block the in-app contract.
