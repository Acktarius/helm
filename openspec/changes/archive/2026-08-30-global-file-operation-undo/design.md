## Context

Helm's operation engine already turns copy, move, delete, rename, create, pack, and trash into journaled jobs. The only in-app undo today is a workspace-owned, single-slot inverse for multi-rename. That slot is not durable, does not cover other jobs, and exposes undo state through the multi-rename preview query.

Undo crosses pane, frontend, VFS, queue, and OS-trash boundaries. The design must keep `helm-ops` workspace-blind (ADR-0020), keep permanent delete explicit (ADR-0025/0029), preserve fast provider paths, survive restarts, and never destroy data that changed after the original action.

## Goals / Non-Goals

**Goals:**

- Provide one predictable, global `file.undo` action for the latest completed mutating job.
- Reverse every successful effect for which Helm can record a complete, safe inverse.
- Persist undo status and recovery data with the queue.
- Refuse on stale paths, collisions, missing recovery data, or active jobs instead of guessing.
- Expose the same command and status to desktop, TUI, and CLI.
- Keep the desktop control small, accessible, and visibly global.

**Non-Goals:**

- Multi-level history, redo, selective undo, or an action-history screen.
- Undoing `file.delete_permanent`, changes made by an external editor/process, or writes performed outside Helm.
- Silently snapshotting arbitrarily large data into Helm's application-data directory.
- Making a provider claim undo when it cannot prove or perform the inverse.
- Making a set of filesystem calls transactionally atomic when the provider cannot do so.

## Decisions

### 1. The operation engine owns one durable global slot

`helm-ops` will own a versioned `UndoReceipt` alongside each mutating job. A receipt identifies the source job, user-facing operation label, submission sequence, and ordered successful effects. The journal records when a receipt becomes ready, is unavailable with a reason, is spent, and when its private recovery artifacts are cleaned.

When the queue is idle, the completed mutating job with the greatest submission sequence becomes the slot. A failed job with no filesystem effect does not replace it. A cancelled or `CompletedWithErrors` job replaces it when it changed something; it is ready only if every successful effect has a safe inverse. A permanent or partly irreversible action replaces the slot with an unavailable descriptor so `Ctrl+Z` cannot unexpectedly skip over it and alter older state.

This extends ADR-0045's single-step model rather than adding an unbounded history. Keeping the receipt in `helm-ops` preserves ADR-0020: the engine still knows jobs and paths, not panes, tabs, selections, or UI focus.

**Alternative considered:** keep one slot in each pane. Rejected because copy/move span panes, jobs complete after focus changes, CLI has no pane concept, and pane ownership would make the same completed job undo differently based on cursor location.

### 2. Undo is a normal reverse job, gated while the queue is active

`file.undo` asks the engine to consume the ready slot and submit one reverse job. The reverse plan preflights every recorded guard, then runs effects in reverse order so leaves are removed before directories and later renames are unwound before earlier ones. It uses the ordinary journal, checkpoints, progress, errors, events, and listing invalidation path.

Undo is unavailable while any mutating job is queued, running, parked, paused, or recovered. This avoids racing an inverse against work whose final effects are not known. If jobs were submitted concurrently, submission order—not whichever disk happened to finish last—defines the newest action once the queue becomes idle.

The slot is marked spent only after submission is durably recorded. A reverse job does not arm a new undo slot; redo is out of scope. If reverse execution partly succeeds before a later race or provider error, its checkpoints remain visible and retry/recovery never repeats completed inverse items.

**Alternative considered:** execute inverse calls directly in `helm-core`. Rejected because it would bypass queue durability, progress, crash recovery, provider negotiation, and the headless product path.

### 3. Receipts record semantic effects, not a replay of the original request

The receipt contains only effects that actually completed:

- `Created(path, proof)` — remove a file only if its content proof still matches; remove a directory only when it is empty after known children are reversed.
- `Relocated(from, to, identity)` — move the entry at `to` back to `from`; user changes made inside the moved entry travel with it, while an occupied `from` refuses the inverse.
- `Replaced(path, backup, proof)` — remove Helm's still-matching result and restore the provider-side backup that held the previous entry.
- `Trashed(original, platform_receipt)` — restore the exact trash item to its original path; an occupied original path refuses restoration.

The receipt is built from runner outcomes, not from the planned item list. Skipped, refused, and never-started items have no inverse. All guards are checked before mutation where possible, then checked again by the provider operation that performs the change; a check followed by an unsafe unconditional write is forbidden.

### 4. Support follows the actual effects of each operation

| Original action | Reverse action | Safety rule |
| --- | --- | --- |
| Copy | Remove new outputs; restore overwritten outputs | Produced files must still match their proof; unknown files keep a directory non-empty and cause refusal |
| Move | Move destination entries back; restore overwritten destinations | Original paths must be free; moved user changes travel back |
| Rename / multi-rename | Apply inverse path pairs as one job | Any occupied original name refuses before writes |
| Create file | Remove the created file | It must still be the unchanged empty file Helm created |
| Make directory | Remove the created directory | It must still be empty |
| Pack | Remove a new archive or restore the prior archive | Published archive must still match its proof |
| Trash | Restore the exact OS-trash item | The trash port must return a restorable receipt and the original path must be free |
| Permanent delete | None | Remains permanent and is reported as such |
| Trash fallback to VFS delete | None | The fallback has no OS restore receipt and must not claim undo |

A batch is globally undoable only when every successful mutating effect has an inverse. This prevents an “Undo” label from promising full restoration while silently leaving an irreversible subset behind.

### 5. Providers supply proofs and journal-owned overwrite backups

Deleting a copied or packed output is safe only when Helm can prove it is still the result it created. `helm-vfs` will expose an opaque, serializable mutation proof with a provider operation to compare it against the current entry. A proof must change when content or the relevant directory child set changes. Streamed writes may derive a content digest while bytes are already passing through the engine; provider fast paths may return a native change token. If neither is available, that destructive inverse is unavailable rather than forcing an extra full-file read or trusting size/mtime alone.

Before an overwrite, the engine moves the old destination to a journal-tagged sibling backup on the same provider. This keeps same-volume rename fast and works for remote providers without copying old bytes into local application data. VFS listings must hide only well-formed, journal-owned undo/staging names, and recovery must address them by the exact recorded tag rather than sweeping a glob.

When a newer action replaces the slot or undo succeeds, cleanup removes obsolete backups through a journaled path. Failed cleanup stays recoverable and visible as a queue/storage error; it never makes the new action look more recoverable than it is.

**Alternatives considered:**

- Trust path, size, and second-resolution mtime. Rejected because a same-size edit can pass that check and be deleted.
- Hash every moved tree before a fast rename. Rejected because it turns an O(1) rename into a full read and breaks Helm's operation budgets.
- Copy every old destination into the queue directory. Rejected because it crosses providers, can double I/O and storage, and makes large remote operations depend on local free space.

### 6. Trash restoration is capability-based and exact

The platform `Trash` port will return `Restorable(receipt)` or `MovedWithoutReceipt(reason)` for a successful move, and will accept the exact receipt for restore. Linux uses the `trash` crate's exact item identity, but Helm performs the final restore with its own atomic no-replace move. The available Windows restore path checks for collisions separately and may overwrite a path created during that race, so Windows reports `MovedWithoutReceipt` until a safe native no-overwrite restore exists; macOS is likewise non-restorable. Any backend that cannot identify and restore the exact item, including a platform limitation or an archive-member fallback, reports success for the trash action but makes the whole action honestly non-undoable in Helm. Manual recovery from the OS Trash remains possible.

Matching “the newest item with this filename” is not allowed. A receipt must carry the platform item identity and original path, and restore must refuse collisions. OS-specific representations stay private to `helm-platform`; the journal stores a versioned portable envelope.

**Alternative considered:** replace OS Trash with a Helm-owned trash directory. Rejected because it contradicts ADR-0025, weakens normal OS recovery, and introduces a second trash users must manage.

### 7. The frontend API exposes one bounded status object

Add `Query::Undo` returning an `UndoInfo` with state (`Empty`, `Busy`, `Ready`, or `Unavailable`), source job id when present, operation label, and a short disabled reason when not ready. Add typed command errors for no slot, busy queue, stale/conflicting paths, and unsupported inverse. Existing `JobUpdated` invalidation is enough: frontends refresh both jobs and undo status when a job changes, so a second event stream is unnecessary.

Register `file.undo` with no arguments. Keep `file.multi_rename.undo` as a compatibility alias, but allow it to consume the global slot only when that slot belongs to a multi-rename job; otherwise it fails with a typed stale/unsupported error rather than undoing an unrelated action. The multi-rename preview no longer carries private slot booleans; the dialog compares the global source job id with its apply job.

### 8. `Ctrl+Z` and the icon invoke the same registered command

The shipped data keymap binds `Ctrl+Z` to `file.undo`; desktop and TUI continue forwarding chords to core. The command palette, CLI, keybinding, multi-rename dialog, and icon all dispatch the same id. User keymap overlays can rebind or mask it normally.

The desktop turns the existing queue progress strip into a global activity row. Progress remains the flexible left control; a quiet square icon button sits at the far right, separated by the existing subtle border and placed above the function-key bar. This location reads as workspace-wide, remains visible when the function-key bar is hidden, and keeps the control next to the jobs whose result it reverses.

Use the regular Phosphor `ArrowCounterClockwise` glyph through Helm's existing generated icon source. The focusable button uses `aria-disabled` when unavailable so keyboard users can reach its explanation. Its accessible label and hover/focus tooltip say `Undo <operation> (Ctrl+Z)` when ready, or the core-provided reason otherwise. It uses existing tokens and control states; no modal confirmation, custom SVG, new icon package, or decorative motion is added.

### 9. The CLI proves the real seam

`helm-cli undo` opens the same durable queue location, prints the current operation/reason, submits `file.undo`, waits for the reverse job, and verifies the domain result through existing command/query paths. Product-loop cases cover copy, move, overwrite restoration, rename/multi-rename, create/mkdir, pack, trash where supported, refusal after an external change, permanent-delete refusal, partial original completion, and restart before undo.

The TUI gains no special local undo state. `Ctrl+Z` resolves through core, and the existing message/queue surfaces show ready, busy, refusal, and reverse-job outcomes.

## Risks / Trade-offs

- **[Provider cannot produce a strong proof]** → Complete the original action, but record it as unavailable for in-app undo with a provider-specific reason.
- **[OS Trash restore support differs by platform]** → Require an exact receipt capability; never infer by filename. Keep manual OS-trash recovery in the message when in-app restore is unavailable.
- **[Crash between filesystem mutation and receipt checkpoint]** → Journal recovery treats the action as non-undoable unless every completed effect and artifact is durably identified; it never invents an inverse.
- **[Race after preflight]** → Use provider operations that refuse collisions/changed proofs at mutation time. Journal any already-completed inverse items and report partial undo honestly.
- **[Hidden overwrite backups consume space]** → Keep only the current slot's required backups, journal cleanup, retry cleanup on startup, and expose cleanup failure.
- **[Single-step history is replaced quickly by background work]** → Define ordering by submission sequence and disable undo while work is active. Multi-level history can build on the receipt format later.
- **[Journal schema changes break older binaries]** → Version new record kinds, preserve recovery of journals with no undo records, and snapshot migration from the current schema.

## Migration Plan

1. Add backward-compatible receipt and status types, journal records, and recovery tests. Existing journals recover with an empty undo slot; old completed jobs are not retroactively guessed into undo entries.
2. Add provider proofs, exact backup tags, and trash receipts behind capabilities. Keep current operation behavior while receipt capture is dark.
3. Arm the global slot for each operation after its regression and crash tests pass, then replace the private multi-rename slot.
4. Add API shapes, command registration, `Ctrl+Z`, CLI/TUI paths, and desktop activity-row control; update snapshots and docs in the same change.
5. Run package-scoped tests while iterating, then the workspace suite, three-OS trash/platform matrix, CLI product loops, desktop Playwright loop, clippy, rustfmt, and operation performance checks before archive.

Rollback before step 3 can ignore the new unarmed receipt records. After the new slot is live, rollback must first let the new binary clean recorded backup artifacts and retain a copy of the journal; an older binary must not be used to guess at unknown undo records.

## Open Questions

None required for implementation. Multi-level undo/redo and a history panel remain separate product decisions.
