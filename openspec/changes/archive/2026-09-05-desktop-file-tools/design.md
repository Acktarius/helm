## Context

R16/R17 are approved for implementation together with file-type icons and an extension column. The desktop uses SolidJS positional rows over bounded core listing windows. Core already implements `SortKey::Ext`; the desktop currently shows Name, Size, Modified. Existing drag/drop is HTML5 and internal-only. OS operations belong behind platform adapters, and file mutations belong to the operation engine.

## Goals / Non-Goals

**Goals:** native desktop file interchange; on-demand file information and application handoff; readable file types/extensions; preserve navigation responsiveness, shared command semantics, conflict handling, and undo.

**Non-Goals:** thumbnails, executable-specific icons, recursive directory size calculation, editing permissions, elevation, downloading remote files for external applications, or redesigning the shell.

## Decisions

1. **Use bundled file-type artwork with deferred resolution.** Existing generic icons appear synchronously. A lazily loaded catalog resolves types from filename/row kind alone, on a bounded visible-window schedule with a bounded cache. This avoids filesystem/native association calls entirely on navigation, works on every platform, and preserves remote speed. Native application-specific icons and thumbnails would require extra I/O and are outside this feature.
2. **Split filename presentation only.** For files, the last non-leading dot separates the Name and Ext cells; dotfiles without another dot and directories retain their full names. Full names remain the source for paths, selections, filtering and accessible labels. Use the existing core extension comparator. Keep positional row reuse, fixed heights, and aligned header/cell columns.
3. **Snapshot intent in core, perform optional native work outside its lock.** Selection beats cursor; drag supplies a generation-checked row fallback. OS exports require every selected provider to produce a real OS path. Explicit handoffs are capped at 16,384 entries and 8 MiB of encoded UTF-8 field data, with the count checked before collection and an actionable smaller-batch refusal. Resolve raw listing names under the epoch/generation guard; refuse names that cannot be represented exactly by the text wire format rather than aliasing their lossy display. Clipboard contents are never interpreted as shell commands. File imports take explicit source paths and pane/tab/expected-directory destinations and enqueue normal copy/move jobs. Destination validation does not depend on listing generation, so unrelated listing updates do not invalidate paste.
4. **Clipboard and drag are platform adapters.** Native file lists carry explicit copy/cut intent. External drag imports default to copy unless a verified native move contract is available; export must not delete files on an unverified drag result. Preserve existing internal copy/Shift-move behavior. Unsupported providers receive a clear actionable refusal, with no silent download or success.
5. **Properties are explicit and bounded.** Inspect metadata only after opening Properties, on a worker independent of listing and the workspace lock. Report supported size/times/type/permissions/link target and missing fields honestly, without traversing directories or following links recursively. Open With hands an OS-accessible file to an explicitly chosen installed application or executable through structured arguments.
6. **Headless proof and shared contracts.** Core/API operations are callable through CLI. Desktop owns native clipboard/drag presentation and dialogs, never file copy loops. TUI must continue to compile and understand shared results. OS-only facilities report their actual support; capability docs record any platform-specific limitations.
7. **Distinguish listing replacement from generation changes.** Existing listing/find generations restart when their session is replaced. Add an opaque `source_id` scalar to each bounded window, allocated once per listing/find session, and require it alongside generation when exporting rendered sources. This catches navigation away and back, and replacement find sessions, without changing sort-generation semantics or adding per-entry work. Zero in legacy/bare-table results does not authorize an export.
8. **Keep transfer preparation off the workspace lock.** Provider handoff projection is explicitly lexical; ordinary path resolution may inspect ownership markers and is unsuitable here. Imports enqueue preparation as well as execution: existence checks and recursive operation planning run on the operation worker. Existing provider ownership checks remain in worker execution.
9. **Let the queue own an accepted Cut.** A clipboard offer may submit one move job. Repeated Paste refers the user to that job instead of creating another move or automatically resuming paused work. Clear a Helm-owned offer only if it still matches and the job completed without failures or skips. On failure, partial completion or cancellation, retain the offer and explain that the user must review the queue or explicitly Cut the remaining files again. Current job summaries cannot prove an exact remaining-source set; do not infer one from file existence or copy unbounded operation receipts. An external owner's offer is not cleared or rewritten by Helm. On macOS, retain even Helm's consumed offer: `changeCount` followed by `clearContents` cannot atomically protect an intervening replacement.

## Risks / Trade-offs

- Clipboard formats and drag callbacks differ by OS → validate exact paths and ownership, document native formats, test malformed inputs and cancellation, keep mutation in Helm's queue.
- Optional work can become a new bottleneck → bound requests/cache/concurrency, coalesce visible types, discard stale delivery, and test navigation with a deliberately stalled worker.
- Metadata on mounted storage can hang → isolate it from listing/workspace locks; bound in-flight work and ignore results after dialog closure.
- More columns on narrow panes → keep extension compact, name flexible and truncation accessible, with no row-height changes.
- No claim of literally zero CPU cost → require zero added filesystem work on listing, bounded UI work, existing budget checks, and before/after evidence.

## Migration Plan

Additive commands and query types require deliberate schema snapshot updates. Existing settings and F5/F6 behavior remain compatible. Document default clipboard shortcuts and text-input routing; roll back this coherent feature change if validation exposes a navigation regression.
