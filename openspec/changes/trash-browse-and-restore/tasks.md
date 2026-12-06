## 1. Platform inventory port and fakes

- [x] 1.1 Split `crates/helm-platform/src/trash.rs` into move, restore, inventory and fake modules without changing behaviour. Verify: the existing trash and receipt tests pass unchanged with `cargo test -p helm-platform`.
- [x] 1.2 Add the inventory port types: item key (opaque, versioned), item fields, source status, unsupported result, cancellation. Extend `FakeTrash` with the following:
  - a seeded inventory, including foreign items, twins, orphans and malformed records;
  - per-source states;
  - restore-to and purge;
  - injected `CrossVolume`, collision and refusal.

  Verify: FakeTrash unit tests in `cargo test -p helm-platform`.
- [x] 1.3 Move receipt restore and inventory-key restore onto one identity-checked restore and purge path, adding the `MissingOrSpent` and twin cases from the MODIFIED requirement. Verify: the existing receipt round-trip tests plus the new twin and stale-key tests pass.
- [x] 1.4 Linux freedesktop adapter:
  - sources: the home trash, then the topdir `.Trash/$uid` (sticky check, no symlink) and `.Trash-$uid` from the cached drive list, with network mounts reported as `NotChecked`;
  - per-source deadline;
  - `.trashinfo` parsing (percent-decoding, relative topdir paths, local `DeletionDate`);
  - `directorysizes`;
  - no-replace restore-to with an `EXDEV` → `CrossVolume` refusal;
  - purge that removes the payload before its info record.

  Verify: tests against a temporary `XDG_DATA_HOME` and a temporary topdir, including insecure `.Trash`, orphans, malformed records and hostile names. Run them on Linux CI, and record in the evidence that they were not run on Windows.
- [x] 1.5 Windows adapter in `trash/windows.rs`:
  - enumerate the Recycle Bin known folder in batches on the STA worker, reading the `DeletedFrom`, `DateDeleted` and `Size` properties;
  - restore and restore-to through `IFileOperation::MoveItem`, with the `PreMoveItem` overwrite/merge veto, a destination recheck and the ADR-0160 consent flags;
  - purge through `DeleteItem` without recycling.

  Add only feature flags to the existing `windows` crate. Verify: unit tests for property mapping and the veto logic. Also run an opt-in `#[ignore]` native test that trashes, lists, restores and purges a uniquely named temporary file, and record its output as Windows evidence.
- [x] 1.6 macOS adapter: the inventory returns `Unsupported` with the Finder reason, and no trash directory is read. Verify: a unit test on the reason mapping. macOS execution is not claimed unless it is run.

## 2. Operation engine jobs

- [x] 2.1 Add `JobRequest::TrashRestore { items, destination }` and `JobRequest::TrashPurge { items }`:
  - plans, journal schema, checkpoints and crash recovery that re-verifies identity before acting;
  - per-item typed failures;
  - restore-collision parking with Skip / Rename / Fail and no Overwrite;
  - recreating missing parents, with the job result listing them.

  Verify: `cargo test -p helm-ops` with FakeTrash and FakeVfs, covering the job-outcome, collision and resume scenarios.
- [x] 2.2 Extend the engine's platform-port exception so that restore and purge never call `VfsProvider`. Publish the undo-barrier descriptors for restore, purge and empty, and update the Windows and Linux reason for trash without a receipt so it names the Trash view. Verify: FakeVfs records no delete or rename for these jobs, plus undo tests for the barrier and for the spent receipt after a restore. Before starting, check the `multi-step-undo-and-redo` change: if it has landed, update its barrier tests too.

## 3. Core Trash route and commands

- [x] 3.1 Add the `PaneRoute::Trash` route and `TrashSession`:
  - off-lock enumeration with generation reconciliation;
  - 100,000-row retention of the newest items, with `truncated`;
  - sort, filter, selection and cursor by key;
  - refresh on open, on `Ctrl+R` and after Helm's own trash, restore and purge jobs;
  - session capture that writes the last File route and drops Trash history entries.

  Verify: `cargo test -p helm-core` using `TrashFixture`, covering bounds, the late result, the restart scenario and the zero-trash-I/O check on ordinary listing.
- [x] 3.2 Register `trash.open`, `trash.restore`, `trash.restore_to`, `trash.purge` and `trash.empty` with argument schemas and plain titles. Add:
  - route dispatch for `F8` / `Delete` (`AlreadyInTrash`), `Shift+Delete` (purge) and `F6` (restore_to);
  - `NotFileRoute` for other file-only commands;
  - confirmation rules for purge and empty that no setting can switch off;
  - snapshot capture and destination capture;
  - `InventoryTruncated`.

  Verify: core command tests, and the registry snapshot updated deliberately. Confirm the keymap snapshot is unchanged.

## 4. API, CLI and test fixtures

- [x] 4.1 Add the `helm-api` route union, trash window query, commands, typed errors and parked-decision shape. Bump the schema snapshot and write the compatibility narrative. Verify: `cargo test -p helm-api`, then review the snapshot.
- [x] 4.2 Add `TrashFixture` to `helm-testkit`: builder, TOML, hostile names, and a deterministic stress generator of at least 150,000 items. Verify: `cargo test -p helm-testkit`.
- [x] 4.3 Add `helm-cli trash-bin list|restore|purge|empty` with `--json`, `--queue` and `--wait`; `--to` and `--on-conflict` on restore; `--confirm` on purge and empty; `--dry-run` on empty. Also wire workspace `exec trash.*`, and leave `helm-cli trash <PATH>` unchanged. Verify: `cargo test -p helm-cli --lib` plus a new non-soak integration target `trash_bin` that runs against FakeTrash.
- [x] 4.4 Product loop (P2), driven through `helm-cli` only:
  1. Trash a fixture file with `helm-cli trash`.
  2. Find it with `trash-bin list --json` by its original path, and assert the deletion time.
  3. Restore it, and assert the bytes are identical at the original path.
  4. Trash it again, recreate the original path, and restore with `--on-conflict skip`. Assert both copies survive.
  5. Purge it with `--confirm`, and assert it is gone from the list.
  6. Run `empty` without `--confirm`, and assert the typed refusal.

  Run the loop against FakeTrash in CI. Run it natively on Linux (isolated `XDG_DATA_HOME`) and on Windows (real Recycle Bin, uniquely named file), and record those outcomes as evidence. Verify: record the e2e outcome per platform in this change (macOS: `notApplicable`, because the inventory is unsupported by design).
- [x] 4.5 Add `helm-cli bench trash-inventory`, which opens, sorts and pages a 150,000-item FakeTrash. Verify: run the bench and record the numbers in `docs/benchmarks.md`. The bench is not gated in `cargo test`; regression tests count retained rows and window sizes instead.

## 5. Desktop

- [x] 5.1 Regenerate the desktop API types. Then add:
  - the pinned Trash entry in the Locations switcher;
  - a Trash panel with name, original location, deleted date and size columns;
  - source status, truncation and the unsupported state with Open Trash in Finder;
  - an action bar with Restore, Restore to other pane, Delete permanently and Empty Trash;
  - context-menu entries;
  - function-key bar labels for the Trash route;
  - core confirmation text, and the reused conflict dialog without Overwrite.

  Verify: Vitest tests, the contrast and row-motion gates, and `vite build`.
- [x] 5.2 Run a Windows desktop check over CDP: open Trash, restore a uniquely named temporary file, and check that `F8` shows the `AlreadyInTrash` hint. Before `Shift+Delete`, assert the pane route and the prompt text (destructive guard). Verify: native evidence recorded. Linux and macOS desktop are not claimed unless they are run.

## 6. TUI

- [x] 6.1 Add a Trash screen in `apps/helm-tui` reached from Locations and the palette. It needs the same columns, source and truncation status, actions, confirmations, conflict prompt and unsupported state. Verify: `cargo test -p helm-tui` with FakeTrash.

## 7. Docs and decisions

- [ ] 7.1 Update the docs:
  - `docs/user-guide.md`: a Trash section covering open, columns, restore, restore elsewhere, conflicts, permanent delete, Empty Trash, `F8` in Trash, and the platform limits (Windows fixed volumes only; Linux network mounts not checked and no cross-file-system restore; macOS uses Finder).
  - `docs/running-helm.md`: the `trash-bin` grammar, the `trash.*` commands and the route-dispatch table.
  - `docs/tc-migration.md`: TC has no built-in Recycle Bin view; `F8` / `Shift+Delete` / `F6` meanings in the Trash view.
  - `docs/tech-stack.md`: the `windows` crate feature flags and the Helm-owned freedesktop reader.
  - `docs/agent-settings-guide.md`: a one-line note that permanent delete from Trash always confirms and is not a setting.
  - `docs/roadmap.md`: status.

  Verify: execute the doc examples against a fixture.
- [ ] 7.2 Write the ADR "Trash browsing is a session-scoped pane route over a platform inventory port". It refines ADR-0025 (in-Helm trash browser), records the Windows shell inventory and restore alongside ADR-0160, the Helm-owned freedesktop reader, the macOS limit, the no-overwrite restore and why `F8` never purges. Update `docs/adr/README.md`. Verify: the ADR is linked from the archived `proposal.md` at archive time.
- [ ] 7.3 Final checks:
  - `cargo fmt --check`;
  - `cargo clippy` for each touched crate with `--all-targets -- -D warnings`;
  - `cargo test --workspace --exclude helm-cli`, then `cargo test -p helm-cli --lib` and the `trash_bin` target;
  - `openspec validate trash-browse-and-restore --strict`.

  Verify: all green, with any pre-existing failures recorded separately from regressions.
