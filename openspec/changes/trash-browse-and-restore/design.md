## Context

See `proposal.md` (Why). Here is what exists today:

- **`os-trash` port (`crates/helm-platform/src/trash.rs`):**
  - `Trash::move_to_trash` / `move_many_to_trash` return `Restorable(TrashReceipt)` or `MovedWithoutReceipt { reason }`, and `restore` / `validate_restore` take an exact receipt.
  - Receipts are native only on Linux. They come from the `trash` crate's `os_limited::list`, and each one matches the `.trashinfo` id, name, original parent and deletion time.
  - Windows recycles through Helm's own `IFileOperation` wrapper (ADR-0160) and returns no receipt.
  - macOS uses `trash::delete` and returns no receipt.
  - `FakeTrash` lives in `helm-platform` and is used by `helm-ops`, `helm-core`, `helm-cli` and `helm-tui` tests.
- **Engine and undo:**
  - The engine reaches the port through `JobRequest::Trash`.
  - Undo restores through a receipt (`operation-undo`), and restore refuses collisions and receipts that are stale or ambiguous.
  - The in-flight `multi-step-undo-and-redo` change turns the single slot into a stack, but keeps barriers and their reasons.
- **Pane routes (ADR-0112):** tabs own typed routes (File, Network, Server, Unavailable). Catalogue routes own a stable row cursor and bounded query state. File-only commands refuse with `NotFileRoute`.
- **Locations** model VFS roots only (system/local/network/remote).
- **Gap:** nothing lists the trash, so an item without a receipt, or deleted outside Helm, cannot be recovered in Helm.

## Goals / Non-Goals

**Goals:**

- Show the current user's trash in a pane with name, original location, deleted date and size, and drive it the same way from desktop, TUI and `helm-cli --json` (P2).
- Restore chosen items to their original path or to the opposite pane's folder. Never overwrite, and keep same-name items apart by platform identity.
- Delete chosen items permanently from the trash, and empty the trash, only after explicit confirmation.
- Keep every existing contract:
  - `F8` / `Delete` stay recoverable delete on file routes.
  - Receipt-based undo keeps its guarantees.
  - Ordinary listings do no extra I/O (P1).
- State per-platform limits plainly instead of guessing.

**Non-Goals:**

- macOS listing and restore. These need Full Disk Access, parsing of Finder's private `.DS_Store`, and Finder scripting (see Decision 7).
- Browsing inside a trashed folder, viewing (`F3`) or quick-viewing trashed content, or copying out of the trash without restoring it.
- Restoring into a remote, archive or other non-OS destination. Restore across file systems on Linux (see Decision 5).
- Live watching of trash directories. The view refreshes on open, on `Ctrl+R` and after Helm's own trash, restore and purge jobs.
- Other users' trash, administrator-wide Recycle Bins, and network-share recycle bins. Trash directories on Linux network mounts are reported as "not checked".
- Making a restore itself undoable (it becomes a barrier; see Decision 9). Arming Undo for Windows trash with exact receipts is deferred (see Open Questions).
- Trash size limits, retention or auto-empty policies. Those belong to the OS.

## Decisions

1. **Trash is a typed pane route, not a Location and not a VFS provider.**
   - `PaneRoute::Trash { filter, cursor }` joins the ADR-0112 route union. It owns a `TrashSession`: inventory, generation, sort, filter, selection and cursor by row key. It has no `ListingSession` and no file cursor.
   - *Rationale:* trash items are not addressable filesystem paths in a shared namespace. Windows stores them as `$R…` files with `$I…` metadata, and Linux keeps the payload apart from its `.trashinfo` record. A synthetic `trash://` provider would leak invented paths into copy and move destinations, favorites, history and undo receipts. The rejected Branch View design (ADR-0074 family) turned down a synthetic provider for the same reason.
   - *Rejected:* a Location kind `trash`. Locations are VFS roots with capacity and availability, and `locations.open` must navigate through the mount table. Trash satisfies neither. The Locations switcher gets a pinned **Trash** entry beside **Browse network**, which is a UI entry point, not a Location.

2. **The inventory is read off-lock, bounded, and kept apart from the listing path.**
   - **When it runs:** `TrashSession` enumerates on a worker thread when the route opens, on an explicit refresh, and after Helm's own trash, restore and purge jobs settle. Results reconcile by session generation, so a late result never replaces a route the user has already left.
   - **Rows:** each row is compact and columnar: key, native name, original path, deleted time, size, kind, source.
   - **Bound:** core holds at most `MAX_TRASH_ROWS = 100_000` rows. When enumeration yields more, a bounded heap keeps the most recently deleted and the window reports `truncated` with the total seen. This is deterministic and keeps the rows people most often want.
   - **Windows sent to frontends:** 64 rows by default, 256 at most, length 0 for a count only. An oversized request is a typed error, matching the catalogue bounds.
   - **No new setting:** the cap is a documented constant, because it protects memory rather than expressing a user preference.
   - **P1:** ordinary file listings never touch trash directories, and opening Locations performs no trash I/O. The entry only opens the route.

3. **Identity is the platform's item identity. Restore re-verifies it where the change happens.**
   - **Row key:** an opaque, versioned string minted by `helm-platform`.
     - Linux: the source trash directory plus the `.trashinfo` basename.
     - Windows: the Recycle Bin item's parsing name, the `$R…` path in its volume's `$Recycle.Bin\<SID>`.
     - Fake: backend and item ids.
   - **Identity proof:** each row carries the same tuple that `TrashReceipt` proves today: original path, name and deletion time.
   - **One shared path:** an action on a row builds an item reference with that proof. The platform restore and purge code re-reads that single item and refuses with `MissingOrSpent` when the item is gone or its proof differs, for example when another app restored or replaced it. Existing receipts go through the same code, so there is one restore implementation, and today's receipt tests keep guarding it.
   - **Items sharing an original path ("twins"):** these are distinct rows because they have distinct keys. Restoring one is exact. When two selected twins are restored to the same destination, the second one is an ordinary destination collision.
   - The `Ambiguous` refusal in `os-trash` stays for lookups by path only, which this change does not add.

4. **Restore never overwrites. Conflicts use the existing parked-job contract.**
   - **Checks:** the destination is checked when the job is planned and again where the change happens.
     - Linux: the existing `rename_no_replace` helper.
     - Windows: a `PreMoveItem` veto in the shell progress sink, plus a recheck immediately before the move, because `IFileOperation` has no atomic no-replace move. The residual race window is documented.
   - **On collision:** the job parks with the choices **Skip** (with apply-to-all), **Restore with another name** (a name the user supplies, or a suggested `name (restored).ext`, validated through the existing destination preflight) and **Cancel**.
   - **Overwrite is never offered.** It would need a backup and an undo story for the occupant. A user who wants to replace the occupant can trash it first, which keeps both copies recoverable.
   - **Missing parent folders** under an existing ancestor on an available volume are recreated, as Explorer and Finder do, and the job result lists them. A missing volume fails the item with a typed `OriginalVolumeUnavailable`.

5. **Restore to another folder is a move done by the platform, limited to what it can do safely.**
   - `trash.restore_to` takes a captured destination folder: the opposite pane's File route, captured with the existing transfer-destination contract. The destination must resolve `to_os_path`. Remote and archive destinations refuse with a typed `DestinationNotLocal`.
   - **Windows:** the shell moves the Recycle Bin item to the folder, including across volumes, with consent elevation as in ADR-0160.
   - **Linux:** a no-replace rename of the payload, followed by removal of its `.trashinfo` (and its `directorysizes` line).
     - Across file systems (`EXDEV`), the item refuses with a typed `CrossVolume` that suggests restoring it to its original location first.
     - A copy-then-purge fallback is deferred, because it would make a half-done state possible inside the trash.

6. **The Linux freedesktop adapter walks the sources itself, with deadlines.**
   - **Sources:**
     - The home trash: `$XDG_DATA_HOME/Trash`.
     - For each local or removable mount in the cached platform drive list (no new probe): `$topdir/.Trash/$uid` (only if `$topdir/.Trash` is a sticky, non-symlink directory, as the spec requires) and `$topdir/.Trash-$uid`.
     - Network mounts are reported as `NotChecked`, because a hung NFS or SMB mount must not block the view.
   - **Deadlines and status:** each source has its own deadline (2 s by default, a constant) and reports `Complete`, `Partial`, `TimedOut`, `Unreadable` or `NotChecked`.
   - **Parsing `.trashinfo`:**
     - `Path=` is percent-decoded to native bytes. In a topdir trash it is relative to the topdir.
     - `DeletionDate=` is local time without a zone. It is converted with the platform local-time helper, and unparsable or ambiguous values become `deleted_at: null` (shown as "Unknown").
     - Payloads with no info file become rows with an unknown original location, so restore-to-original is unavailable for them while restore-to-folder and purge stay available. Info files with no payload are counted and skipped.
   - **Sizes:** sizes come from one `lstat` per payload. Folder sizes come from the `directorysizes` cache when present; otherwise they are unknown. There is no recursive walk.
   - *Rationale:* the `trash` crate's `os_limited::list` scans every mount with no deadline and no per-source status. Helm already parses `.trashinfo` ids, so owning the read side costs little and makes the time bounds enforceable. Restore and purge share the identity checks from Decision 3.

7. **On macOS the view is honestly unsupported.**
   - The inventory port returns `Unsupported { reason }`, and the Trash view shows that reason with an **Open Trash in Finder** action through `system-open`.
   - *Why there is no listing:*
     - Since macOS 10.15, `~/.Trash` (and `/Volumes/*/.Trashes/<uid>`) can be read only with Full Disk Access.
     - The original location of each item is stored only in Finder's undocumented `.DS_Store` "put back" records.
     - Put Back is available only by scripting Finder through Apple Events, which needs its own permission.
   - Listing names without an original location, or asking for Full Disk Access, would promise more than Helm can keep. This is recorded as deferred, not solved.

8. **The Windows adapter uses the shell, reusing ADR-0160's machinery.**
   - **Reading:** the inventory comes from `SHGetKnownFolderItem(FOLDERID_RecycleBinFolder)` on the existing STA worker. It is enumerated in batches with cancellation checks between batches.
   - **Properties per item:** the parsing name, the display name, `System.Recycle.DeletedFrom`, `System.Recycle.DateDeleted` (UTC), `System.Size` (which covers folders too, from the `$I` record) and the item's attributes.
   - **Writing:** restore and purge run through `IFileOperation` (`MoveItem`, or `DeleteItem` without `FOFX_RECYCLEONDELETE`), with `FOFX_SHOWELEVATIONPROMPT` and per-item sink results, as in ADR-0160.
   - **Scope:** the shell view covers the current user's bins on fixed volumes. Removable FAT drives and network shares have no Recycle Bin, and the user guide says so.
   - **Dependencies:** the only additions are feature flags on the existing `windows` crate (property-system and `PROPVARIANT` modules). No new crate is added, and `docs/tech-stack.md` and the ADR record the flags.

9. **Delete keys in the Trash view: F8 never deletes permanently. Restore, purge and empty are undo barriers.**
   - **Keys:**
     - On a Trash route, `file.trash` (`F8`, `Delete`) refuses with a typed `AlreadyInTrash` error, and the hint names `Shift+Delete`. So `F8` never leads to permanent deletion anywhere, which keeps ADR-0025's promise intact.
     - `file.delete_permanent` (`Shift+Delete`) dispatches `trash.purge`.
     - `file.move` (`F6`) dispatches `trash.restore_to` toward the opposite pane.
     - Other file-only commands refuse with `NotFileRoute`, as on catalogue routes.
     - This is route dispatch in core, not new keymap data, so the keymap snapshot is unchanged.
   - **Confirmations:**
     - `trash.purge` and `trash.empty` refuse without `confirmed: true` no matter what `safety.confirm_trash` or `safety.confirm_permanent_delete` say. This matches the fallback rule for permanent delete.
     - `trash.restore` needs no confirmation, because it never overwrites.
   - **Undo:** restore, purge and empty jobs publish unavailable undo descriptors (barriers) with plain reasons: "Restored items can be sent to Trash again with F8", and "Permanently deleted items cannot be recovered". This is the same barrier concept that `multi-step-undo-and-redo` keeps, so it composes with either the single slot or the stack.
   - A restore that consumes an item which an older receipt names makes that receipt `MissingOrSpent`, which is existing behaviour.

10. **Empty Trash acts on the confirmed snapshot.**
    - `trash.empty` captures the inventory generation. The job plans exactly the items in that snapshot, so items trashed after confirmation are left alone, and items already gone count as `MissingOrSpent` skips.
    - A truncated inventory refuses `trash.empty` with a typed `InventoryTruncated` error. The user narrows the view or uses the OS facility, and the refusal says so. Helm never empties what it has not listed.
    - Purging one item at a time (rather than calling `SHEmptyRecycleBin`) costs speed on very large bins, but it is the only way to keep the snapshot promise.

11. **A Trash route is session-scoped.**
    - Session capture writes a Trash tab as its most recent File route in history (or the safe local root), and drops Trash entries from the persisted history.
    - *Rationale:* `session.toml` v2 fails on unknown route kinds (ADR-0112). Persisting a new kind would make a downgrade lose the whole session, and reopening the Trash is cheap. No session version bump.

12. **Fakes and fixtures.** `FakeTrash` remains in `helm-platform`, where the port and its many existing consumers live. It gains the following:
    - a seedable inventory, including items "deleted by another app" (no receipt) and twins;
    - orphans and malformed records;
    - per-source states: complete, partial, timed out, unreadable, not checked;
    - restore-to, purge and empty;
    - injected refusals, collisions and `CrossVolume`.

    `helm-testkit` adds `TrashFixture`. It builds inventories from a builder or TOML, reuses the hostile-filename set for names and original paths, and offers a 100,000-item stress generator. Core, ops and CLI tests use these. Real-OS adapters are covered by opt-in native tests that use isolated roots: on Linux a temporary `XDG_DATA_HOME` and a temporary mount topdir; on Windows a uniquely named temporary file in the user's real Recycle Bin. These tests are `#[ignore]` by default, because they touch user state.

## Risks / Trade-offs

- **`elevated-operation-retry` also modifies `operation-engine` "Every operation goes through the VFS".** It adds the elevated-helper exception. Whichever change archives second rebases its MODIFIED text onto the other's, keeping both exceptions.
- **Large Recycle Bins are slow to enumerate through the shell.** Enumeration runs off-lock with progress, batches can be cancelled, and the 100,000-row cap applies. A `helm-cli bench trash-inventory` measurement against `FakeTrash` stress fixtures guards the core side. Shell latency is measured, not gated.
- **The Windows no-overwrite check is not atomic.** The shell has no no-replace move. The `PreMoveItem` veto plus the recheck shrinks the window but does not close it. This is documented, and Linux uses a true no-replace rename.
- **Linux `DeletionDate` is local time without a zone.** Across DST changes or time-zone moves, displayed dates can be off by the offset. Identity never relies on the displayed date alone; the proof uses the raw recorded value.
- **Per-item Empty Trash is slower than the OS's bulk empty.** That is accepted for snapshot correctness, and progress and cancellation are visible in the queue.
- **Other applications change the trash while it is visible.** There is no watcher, so rows can be stale. Every action re-verifies identity and reports `MissingOrSpent` per item; `Ctrl+R` and job completion refresh the view.
- **Route dispatch of `F6` and `Shift+Delete` gives existing chords a route-specific meaning.** This is mitigated by the following: the action bar and function-key bar show the meaning, the purge confirmation always says "permanently", and `F8` deliberately does not purge.
- **The macOS gap is visible.** It is mitigated by an explicit unsupported state with a working route to Finder, and it is listed as deferred in the user guide and the roadmap.

## Migration Plan

This change is additive:

- **API:** the `PaneRoute` union gains `Trash`, which bumps the schema snapshot. The compatibility narrative: existing callers that never open Trash see no change, and exhaustive consumers in desktop, CLI and TUI are updated in the same change.
- **Session:** `session.toml` is unchanged (Decision 11).
- **Receipts:** existing receipts stay valid. The Linux receipt wire format is unchanged and now resolves through the shared restore path.

There is no data migration.

## Open Questions

- Should Windows `move_to_trash` return exact receipts? `PostDeleteItem` provides the newly created Recycle Bin item, so this is possible, and it would arm `Ctrl+Z` for Windows trash. It is deferred to keep this change surgical. Doing it would modify `operation-undo`'s Windows wording again.
- Should `Delete` in the Trash view offer the permanent-delete confirmation, as Explorer does, instead of refusing with a hint? The current choice favours ADR-0025's "`F8`/`Delete` never permanent".
- Should `trash.restore` have a dedicated default chord in the Trash view? Today it is reached through the action bar, the context menu, the palette and `F6` (restore elsewhere).
- Should Linux trash directories on network mounts get an explicit **Check network volumes** action, rather than staying `NotChecked`?
