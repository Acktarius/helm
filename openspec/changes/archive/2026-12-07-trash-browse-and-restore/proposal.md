## Why

Finder, Explorer and Dolphin let users open the Trash or Recycle Bin later, see where each item came from and when it was deleted, and put it back. Helm sends `F8` / `Delete` to the OS trash (`os-trash`, ADR-0025, ADR-0160) and can undo that one step when the platform returns an exact restore receipt (`operation-undo`; extended by the in-flight `multi-step-undo-and-redo`). Outside that path there is no recovery in Helm: an item deleted earlier, deleted by another application, deleted before a Helm restart, or deleted on a platform without receipts (Windows and macOS today) can only be recovered by leaving Helm. ADR-0025 left an in-Helm trash browser as a future product decision. This change makes it.

## What Changes

- **Trash view in a pane:** a new typed pane route, `Trash`, opened from the Locations switcher, the command palette (`trash.open`) and `helm-cli`. It lists the current user's trash as a virtual, read-only listing with columns for name, original location, deleted date and size. Rows are sorted and filtered in core and read through bounded windows (64 rows by default, 256 at most, length 0 for a count only). Core holds at most 100,000 rows, keeping the most recently deleted, and reports when the list is truncated. The trash is read only when the view is opened or refreshed, and never during an ordinary file listing.
- **Restore (Put Back):** `trash.restore` returns the chosen items to their original paths. `trash.restore_to` (and `F6` in the Trash view) restores them into the folder shown in the opposite pane. Items are addressed by their platform trash identity, not by name, so items with the same name or the same original path are distinguished by original location and deleted date. An occupied destination is never overwritten. The job pauses with **Skip**, **Restore with another name** or **Cancel**, using the existing parked-job conflict contract. Missing parent folders on an available volume are recreated.
- **Delete permanently from Trash and Empty Trash:** `trash.purge` (`Shift+Delete` in the Trash view) and `trash.empty` always require explicit confirmation, regardless of any setting. Empty Trash acts only on the items that were listed when the user confirmed. `F8` / `Delete` never delete permanently: in the Trash view they refuse with a typed `AlreadyInTrash` hint. Their behaviour on file routes is unchanged.
- **Platform adapters in `helm-platform`:** a trash inventory port alongside the existing `Trash` move/restore port.
  - Windows: the shell's Recycle Bin folder (the per-volume `$Recycle.Bin` stores for the current user), with restore and purge through `IFileOperation` and the consent behaviour from ADR-0160.
  - Linux: the freedesktop Trash specification. Sources are the home trash and the `$topdir/.Trash/$uid` and `$topdir/.Trash-$uid` directories on local mounts. Each item is read from its `.trashinfo` file.
  - macOS: shows an honest **unsupported** state with an "Open Trash in Finder" action. Listing `~/.Trash` requires Full Disk Access, the original location lives only in Finder's private `.DS_Store` records, and Put Back requires scripting Finder.
- **One restore path:** exact receipts from Helm's own trash jobs (used by Undo) and items picked in the Trash view are restored by the same identity-checked platform code.
- **Undo interplay:** restore, purge and empty jobs are explicit undo barriers. The "undo unavailable" reason for trash without a receipt now names Helm's Trash view as the recovery route on Windows and Linux.
- **CLI:** `helm-cli trash-bin list|restore|purge|empty` with `--json`. `purge` and `empty` refuse without `--confirm`, and `empty` supports `--dry-run`. Workspace `exec trash.*` uses the same core commands. The existing `helm-cli trash <PATH>` is unchanged.
- **Test fakes:** `FakeTrash` gains a seedable inventory, foreign items, twins, orphans, per-source faults and restore-to/purge. `helm-testkit` gains a `TrashFixture` builder, which includes hostile names and a 100,000-item stress inventory.
- **No new settings.** The confirmations for permanent delete from Trash are not configurable, so `docs/agent-settings-guide.md` gains no setting entry. A one-line note there says that Trash actions are not settings.

## Capabilities

### New Capabilities

- `trash-browser`: the Trash pane route, bounded inventory, restore / restore-to / purge / empty actions, how keys behave in the Trash view, session behaviour, unsupported-platform state, and the CLI grammar.

### Modified Capabilities

- `os-trash`: a trash inventory port with platform adapters, restore to an alternate folder, permanent purge of a chosen trash item, and identity-based restore of items that share an original path (MODIFIED "Restore refuses collisions and twins").
- `operation-engine`: restore-from-trash and purge-from-trash job kinds; the platform-port exception in "Every operation goes through the VFS" now covers restore and purge (MODIFIED).
- `operation-undo`: Trash-view actions are undo barriers; the recovery reason for trash without a receipt names the Trash view (MODIFIED "Unsupported inverse operations explain recovery concisely").
- `workspace-session`: a tab may own a Trash route, which is session-scoped and is not written to `session.toml` (MODIFIED "Workspace holds two pane columns with independent tab strips").
- `frontend-api`: an additive `PaneRoute::Trash`, the trash inventory window query, typed trash actions and errors, and the schema snapshot.
- `command-registry`: registered `trash.*` commands with no new global chords.
- `fake-vfs-harness`: a `TrashFixture` for seeding fake trash inventories.

`keymap` is unchanged: no default binding is added or changed, so the keymap snapshot is unchanged. `locations` is unchanged: Trash is a route, not a Location, because it is not a VFS root.

## Impact

- `crates/helm-platform`:
  - `trash.rs` split into move, restore, inventory and fake modules.
  - A Windows Recycle Bin inventory, restore and purge in `trash/windows.rs` that adds feature flags to the existing `windows` crate (no new crate).
  - A Helm-owned freedesktop inventory walker with per-source deadlines.
  - The existing Linux receipt restore moves onto the shared identity-checked restore.
- `crates/helm-ops`: `JobRequest::TrashRestore` / `TrashPurge`, plans, conflict parking (Skip/Rename/Fail, never Overwrite), journal and recovery, and undo-barrier descriptors.
- `crates/helm-core`: the Trash route and inventory session (off-lock enumeration, generation, sort/filter, selection, capture), route dispatch for `F6` / `Shift+Delete` / `F8` in the Trash view, the `trash.*` commands, and session capture that skips Trash routes.
- `crates/helm-api`: route union, query, commands and errors; schema snapshot bump with a compatibility narrative.
- `crates/helm-testkit`: `TrashFixture`.
- `apps/helm-cli`: `trash-bin` subcommands and workspace `exec`.
- `apps/helm-desktop`: a Trash entry in the Locations switcher, a Trash panel, an action bar, confirmations, a reused conflict dialog, and the unsupported state.
- `apps/helm-tui`: the Trash screen, actions and confirmations.
- Docs:
  - `docs/user-guide.md`: a Trash section.
  - `docs/running-helm.md`: CLI and commands.
  - `docs/tc-migration.md`: Recycle Bin note and `F8` in the Trash view.
  - `docs/tech-stack.md`: `windows` crate features.
  - `docs/agent-settings-guide.md`: the "not a setting" note.
  - `docs/roadmap.md`: status.
  - A new ADR that refines ADR-0025 and ADR-0160.

## Decision record

- [ADR-0181: Trash browsing is a session-scoped pane route over a platform inventory port](../../../../docs/adr/0181-trash-browsing-session-route-platform-inventory.md)
