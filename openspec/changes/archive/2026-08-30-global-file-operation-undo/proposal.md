## Why

Helm can undo a multi-rename, but every other completed file operation is one-way inside Helm even when a safe inverse exists. A single global undo command gives users one predictable recovery action for work that can span both panes and finish in the background.

## What Changes

- Add one persisted, workspace-global undo slot owned by the operation layer. The latest completed file job replaces the slot; it is never tied to the focused pane.
- Add `file.undo`, bound to `Ctrl+Z`, which submits one reverse job after the queue becomes idle.
- Record durable undo receipts for successful copy, move, rename, multi-rename, create, make-directory, pack, and trash effects when Helm can reverse them safely.
- Refuse undo instead of overwriting or deleting a path that no longer matches the recorded result. Partial original jobs expose and reverse only their successfully completed, still-safe effects.
- Keep permanent delete, external-editor changes, and provider operations without a safe inverse explicitly non-undoable. They never claim recoverability.
- Replace multi-rename's private undo slot with the shared global slot while retaining `file.multi_rename.undo` as a compatibility alias to `file.undo`.
- Expose bounded undo status through the frontend API: availability, operation label, disabled reason, and the source job id.
- Add a small counter-clockwise-arrow button at the right edge of the global activity strip, beside queue progress and above the function-key bar. Its label and tooltip name the pending action and `Ctrl+Z`; it is disabled with an honest reason when undo is unavailable.
- Add a headless `helm-cli undo` product loop and document the support and refusal rules.

## Capabilities

### New Capabilities

- `operation-undo`: The global single-step undo model, durable receipts, safe reversal rules, supported operations, and headless behavior.

### Modified Capabilities

- `operation-engine`: Completed jobs produce durable inverse receipts and undo runs as an ordinary journaled reverse job.
- `queue-persistence`: Undo state, overwrite backups, cleanup, and crash recovery become part of the durable queue contract.
- `vfs-provider`: Providers hide and recover journal-owned undo backup artifacts and expose whether a safe inverse is available.
- `os-trash`: Recoverable trash returns enough identity to restore the exact item, or reports that in-app undo is unavailable on that path/platform.
- `frontend-api`: Frontends can query bounded global undo status and receive typed refusal details.
- `command-registry`: `file.undo` is registered and the former multi-rename undo command becomes a compatibility alias.
- `keymap`: The shipped map binds `Ctrl+Z` to global file undo.
- `queue-ui`: Desktop chrome exposes the global undo button beside queue progress with accessible enabled and disabled states.
- `multi-rename`: Multi-rename uses the global undo slot instead of a private slot.
- `desktop-multi-rename`: The dialog reflects and invokes global undo without owning separate undo state.
- `helm-cli-ls`: The headless client can query and execute global undo for the product loop.
- `user-docs`: User-facing operation and keybinding docs explain what can be undone and why an undo may be refused.

## Impact

- `helm-ops` gains versioned undo receipts in its durable journal and reverse-job planning.
- `helm-core` owns command routing and publishes global undo status without moving operation logic into panes or frontends.
- `helm-platform` extends its trash port with restore identity/capability while keeping all OS-specific code in that crate.
- `helm-api` adds snapshot-guarded undo query and error shapes; desktop, TUI, and CLI consumers must be updated together.
- The desktop reuses the existing Phosphor icon set and activity-strip styling; no new UI or icon dependency is needed.
- The operation journal schema changes and therefore needs backward-compatible recovery and crash tests. Provider paths that cannot supply a safe reversal remain usable, but report the completed action as non-undoable.

## Product-loop evidence

- CLI: `cargo test -p helm-cli --test undo` passed. The cases drive the durable queue through the CLI boundary and verify copy removal, move/rename restoration, create/mkdir/pack reversal, exact overwrite restoration, supported trash restore, restart recovery, and refusal preservation on disk.
- TUI: `cargo test -p helm-tui ctrl_z` passed. The focused terminal cases send `Ctrl+Z` through core key resolution and verify ready, empty, busy, unavailable, and stale outcomes without TUI-owned undo state.
- Desktop: the scoped real Tauri/WebKit Playwright run passed against the release binary built with `e2e-testing`. It verified the icon is outside both panes, Empty/Busy/Ready states, pointer and `Ctrl+Z` parity, copy removal, a visible reverse job, and byte-identical preservation after stale refusal.
- Repeatable entry points are recorded in `e2e.json` and `scripts/e2e-undo-{cli,tui,desktop}.sh`.

## Final verification

- All eight affected Rust packages passed their package test and Clippy runs. Workspace Clippy passed with `-D warnings`; the undo work-count suite, Criterion listing smoke, and `helm-cli bench --check` with the CI multiplier all passed.
- A clean sequential `cargo test --workspace` run passed, including the full CLI soak set. An earlier parallel run had one harness-only false failure while the desktop E2E build temporarily installed its ignored Playwright capability file; the isolated test also passed after cleanup.
- The API schema snapshot passed with no pending snapshot files. The undo trash contract passed all nine tests on Linux. The manual CI workflow contains the same workspace/platform suite for Ubuntu, Windows, and macOS; its Windows/macOS runs still require a pushed ref and manual dispatch.
- `cargo fmt --check` still reports formatting drift introduced by pre-existing commit `e479fe42` in TUI trash-confirmation and core settings tests. No file changed by global undo appears in that diff; scoped formatting and every changed-package Clippy run are clean.

## Decision record

This change is recorded as ADR-0084
(`docs/adr/0084-global-undo-is-one-durable-operation-slot.md`).
