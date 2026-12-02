## Context

See proposal.md. The queue already journals plain decisions and rejects stale question generations. ConflictCard retains the rendered observation across polls. ADR-0084 forbids weak size/time identity for Undo; Windows guarded relocation and exact trash restore are unsupported. ADR-0144 already hides partial initial desktop rows.

## Goals / Non-Goals

Preserve durable job ownership, modeless pane access and bounded frontend state. Do not implement Windows inverse operations using weak proofs or change ordinary listing enumeration. No global cache purge, machine restart, or new test infrastructure.

## Decisions

- Keep the conflict as a modeless overlay with a bounded scroll area. Initially focus Skip; cycle Tab locally, consume card keys, restore the previous connected control only when the card still owns focus. Clicking outside remains possible. Do not steal focus from an already-open modal.
- Add OverwriteOlder to shared decision/policy enums. Availability requires copy/move of regular files with known timestamps. At execution compare fresh source and destination metadata again; only strictly older targets may be replaced. Equal/newer targets are skipped. Unknown/type changes refuse without writing. Apply-to-all remains durable and job-scoped. Older readers reject the new enum value explicitly; rebuild all workspace frontends together.
- Keep unsupported Windows rename/trash Undo unavailable, with short recovery guidance. Query authoritative Undo status before shell activation regardless of binding, and consume unavailable activation without submitting file.undo. Ready activation still uses the registered command.
- Add optional source identity to bounded pane chrome. A full pair must agree on source; a hot-path window crossing sources rereads chrome before publishing. This avoids refreshing chrome on every streaming update while preventing old breadcrumbs/new rows. Retry incoherent pairs a bounded number of times.
- Reuse existing deterministic DOM/FakeVfs tests and native CDP drivers. Record actual bytes/order/path effects. Describe cache state honestly: a fresh process is not proof of a cold disk.
- Delete-confirmation follow-up: keep initial dialog focus and its existing Enter default. Left/Right cycles enabled action buttons relative to Delete in display order, without answering. Focused buttons retain native Enter activation; vertical keys still scroll the target list.

## Risks / Trade-offs

- Focus arrives during another dialog → leave that dialog's focus alone; Review can reopen the conflict.
- Conditional overwrite loses timestamp evidence → refuse rather than interpreting unknown as older.
- Windows Undo remains limited → disabled controls and a concise reason precede activation; Recycle Bin remains the recovery path.
- Native storage-cold baseline cannot be proven without cache control → retain this measurement as an explicit pending acceptance check if the host cannot provide it.

## Migration Plan

Regenerate the API schema/types and rebuild CLI, TUI and desktop. Existing journal decisions remain valid. New OverwriteOlder decisions require this version when reopening the queue. Existing chrome consumers can ignore the additive optional source field.
