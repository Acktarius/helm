## Context

Single rename currently uses `NamePromptDialog` with an empty draft. The shell has one command gateway, rows are virtualized and keyed by display position, and all file mutations use the operation engine. Multi-rename already has a separate preview contract.

## Goals / Non-Goals

**Goals:** a prefilled, accessible single-item editor that handles input, async rename results and target changes predictably.

**Non-Goals:** batch rename UI changes, slow-click rename, F2 rebinding, frontend filesystem mutation, or bypassing Undo/conflict policy.

## Decisions

1. Shift+F6 and context-menu Rename open inline editing for the current/captured item alone, even when unrelated items are marked. Route the existing command intent through the gateway; all submission still uses core and the operation engine. A bounded core edit intent identifies the source independently of the row DOM position. The frontend may hold draft text and this opaque edit token, but never a second selection/cursor model.
2. Prefill the whole basename. Select everything for directories, extensionless names and single-leading-dot names such as `.bashrc`; for regular files with a later dot select everything before the last dot, leaving the last extension unselected but editable (`report.tar` in `report.tar.gz`, `.config` in `.config.json`). Fit the input within the filename cell without changing row height; horizontally scroll long draft text inside the editor. Expose an accessible rename label and inline errors.
3. Enter submits once and is consumed, including IME composition and key-repeat handling; Escape cancels. Input Copy/Cut/Paste, selection, Delete and arrows edit text. Ordinary click-away, scrolling that would recycle the edited row, or pane/tab navigation must not silently commit or lose text: suspend the inline editor while retaining one draft per workspace and show a visible Resume rename / Discard action. Resume returns to the originating tab and reveals the validated item; explicit Discard/Escape drops the draft. Starting another rename while a draft exists offers Resume or Discard first. Closing the originating tab discards only through an explicit discard decision. This makes draft loss visible without freezing normal navigation.
4. Validate basename and target in core; unchanged names close without a job. Preflight collision or invalid name leaves the draft and error inline. Submit under the existing desktop Ask conflict policy; a late collision parks the job and is resolved through explicit conflict handling, never implicit overwrite. Keep the draft associated with that job and resume editing on rename refusal/failure; do not allow a second rename submission while the first is pending.
5. Keep the edit token tied to source/listing identity and object evidence, not index or basename alone. Refresh can reattach only after core validates continuity; disappearance/replacement suspends the draft with a stated error and allows copy/discard of its text, never retargeting another item. On successful rename use `pane-operation-reconciliation` to follow the destination, reveal it after sorting and retain global Undo.

## Risks / Trade-offs

- Draft persistence adds a small UI lifecycle → one bounded workspace draft; no persisted session format or multi-editor system.
- Recycling can attach an editor to another row → opaque validated intent, conditional rendering and native scroll/refresh tests.
- Enter might also activate an executable → input ownership and event propagation regression with a launch marker remaining absent.
- Conflict arrives after preflight → honor existing Ask policy and do not report success until the job outcome.

## Migration Plan

Land after `pane-operation-reconciliation`; verify Enter interaction with `pane-item-activation` when both are present. Update the shell context-action specification and inventory, API snapshots/consumers if adding edit-intent wire types, and chained UI tests that expected a dialog. CLI continues to drive the same rename mutation and Undo. Roll back editor and route together; no stored-data migration.

## Open Questions

No blocking product question. The chosen Resume/Discard behavior is a proposal decision recorded here for review; native acceptance must establish that its controls remain accessible at 1024×640 and 200% text size.
