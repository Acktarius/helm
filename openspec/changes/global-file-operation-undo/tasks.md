## 1. Shared contracts and test doubles

- [ ] 1.1 Add failing `helm-api` schema/snapshot tests for `UndoInfo`, undo states, source job labels, and typed empty/busy/unsupported/stale errors; then add the wire types.
- [ ] 1.2 Add failing `helm-vfs` conformance tests for strong mutation proofs, same-size edits, exact undo-backup tags, hidden listings, and lookalike preservation; then extend `VfsProvider` and `FakeVfs`.
- [ ] 1.3 Implement local-provider proof and journal-owned sibling-backup support, with real-disk regression tests that do not use wall-clock assertions.
- [ ] 1.4 Implement SFTP/archive capability reporting and supported proof/backup paths without weakening unsupported providers to size/mtime guesses; cover each provider branch with narrow tests.
- [ ] 1.5 Add failing `helm-platform` tests for restorable and non-restorable trash outcomes, exact receipt round-trip, stale receipt, twins, and occupied-original refusal; then extend `Trash` and `FakeTrash`.
- [ ] 1.6 Implement exact Linux/Windows trash receipt restore through the existing `trash` crate and explicit non-restorable capability on unsupported backends, with the three-OS platform test matrix.

## 2. Durable undo journal

- [ ] 2.1 Add `helm-ops` receipt/effect/origin models for created, relocated, replaced, and trashed effects, including versioned serialization and reverse-order planning tests.
- [ ] 2.2 Add failing journal migration tests for current legacy journals, ready/unavailable/spent slots, submission ordering, torn tails, and interrupted undo records; then implement the new record kinds.
- [ ] 2.3 Journal exact overwrite-backup ownership before publication and prove with fault injection that recovery never loses or guesses a backup tag.
- [ ] 2.4 Add journaled obsolete-backup cleanup and startup retry, with tests for cleanup refusal, exact-tag deletion, and preservation of lookalike user entries.
- [ ] 2.5 Add crash-simulation cases at receipt, slot-arm, slot-spend, inverse-item, and cleanup checkpoints; verify recovered state never claims more undoability than the durable facts allow.

## 3. Operation engine reversal

- [ ] 3.1 Write runner regression tests that distinguish completed mutation, skip, refusal, and never-started items; then emit semantic receipt effects only for completed mutations.
- [ ] 3.2 Implement created-file/directory reversal with proof checks, leaf-first removal, non-empty-directory refusal, and changed-output preservation tests.
- [ ] 3.3 Implement move/rename/multi-rename relocation reversal with occupied-source preflight, provider refusal at mutation time, and tests that later edits travel back.
- [ ] 3.4 Implement copy/move/pack overwrite backups and replacement reversal, including exact prior-byte restoration and rollback tests for failure between staged steps.
- [ ] 3.5 Implement exact trash receipt reversal and non-restorable trash barriers, including archive/provider-delete fallback coverage.
- [ ] 3.6 Implement global slot selection by submission sequence, active-queue gating, irreversible barriers, and partial/cancelled original-job rules with focused engine tests.
- [ ] 3.7 Submit undo as one ordinary reverse job with progress, bounded errors, events, checkpoints, recovered resume, and no redo arming; add queue-level integration tests.
- [ ] 3.8 Add work-count or benchmark checks showing fast rename stays O(1), streamed proof capture performs no second full read, and listing paths do not scan receipt history.

## 4. Core commands, query, and keymap

- [ ] 4.1 Add failing `helm-core` tests for bounded `Query::Undo`, job-event invalidation, and empty/busy/ready/unavailable projections; then wire the engine state through the workspace/API boundary.
- [ ] 4.2 Register `file.undo`, route it to one reverse submission, and add typed command tests for every refusal class.
- [ ] 4.3 Replace the workspace private multi-rename slot with global receipt ownership; keep `file.multi_rename.undo` as a type-safe multi-rename-only alias and update multi-rename tests.
- [ ] 4.4 Bind `Ctrl+Z` in the shipped TOML keymap, update registry/default-binding snapshots deliberately, and test user rebind/mask precedence plus terminal delivery.
- [ ] 4.5 Regenerate and review frontend API schema/snapshots and every Rust/TypeScript consumer affected by the new query and error variants.

## 5. Headless and terminal product paths

- [ ] 5.1 Add `helm-cli undo` status/execute/wait handling against the durable queue, with unit tests for ready, empty, busy, unsupported, stale, and failed reverse jobs.
- [ ] 5.2 Add CLI product-loop tests for copy/remove, move-back, rename/multi-rename, create/mkdir, pack, exact overwrite restoration, supported trash restore, and restart-before-undo.
- [ ] 5.3 Add discriminating CLI refusal loops for changed copied output, occupied move source, permanent delete, unsupported trash restore, and partial original completion; assert filesystem effects, not printed strings alone.
- [ ] 5.4 Route `Ctrl+Z` through the TUI's core resolver and show query/error-derived status through existing message/queue surfaces, with terminal integration tests and no TUI-owned undo state.

## 6. Desktop global control

- [ ] 6.1 Add frontend API/store tests for undo query invalidation on `JobUpdated` and for all four status states; then load global undo state without deriving it from event payloads.
- [ ] 6.2 Vendor the regular Phosphor `ArrowCounterClockwise` glyph through Helm's existing generator and license path, without hand-editing the generated icon module.
- [ ] 6.3 Refactor queue progress into one global activity row and add the right-edge undo icon button using existing tokens, responsive layout, focus-visible styling, `aria-disabled`, accessible labels, and hover/focus explanation tests.
- [ ] 6.4 Route icon activation through the shared `file.undo` command path and prove unavailable states dispatch nothing while ready state produces a visible reverse job.
- [ ] 6.5 Update the multi-rename dialog to compare global source job id with its apply job, dispatch `file.undo`, and explain when a newer action replaced it; update unit and autorun coverage.
- [ ] 6.6 Add real Tauri/Playwright product loops for icon placement outside both panes, keyboard/pointer parity, ready/busy/empty states, copy undo side effect, and stale refusal preservation.

## 7. Documentation and final verification

- [ ] 7.1 Update the user guide, running guide, TC migration table, command/keymap references, and relevant scoped architecture text with global ownership, `Ctrl+Z`, icon location, supported actions, and refusal reasons.
- [ ] 7.2 Run `cargo fmt --check` and package-scoped tests/clippy for `helm-api`, `helm-vfs`, `helm-platform`, `helm-ops`, `helm-core`, `helm-cli`, `helm-tui`, and `helm-desktop`; fix only regressions from this change.
- [ ] 7.3 Run desktop frontend unit tests, typecheck/build, accessibility checks, and the scoped real-webview Playwright suite for undo.
- [ ] 7.4 Run `cargo test --workspace`, workspace clippy with `-D warnings`, API snapshot review, three-OS CI/platform checks, and operation benchmark gates before claiming the cross-cutting change complete.
- [ ] 7.5 Record the CLI and desktop product-loop outcomes in this change, archive only after every task passes, then run the required archive-to-ADR judgment for the new durable undo boundary.
