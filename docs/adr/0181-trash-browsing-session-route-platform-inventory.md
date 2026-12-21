# 0181. Trash browsing is a session-scoped pane route over a platform inventory port

- **Status**: Accepted — refines [ADR-0025](0025-recoverable-delete-is-os-trash-via-platform.md) (adds an in-Helm Trash browser while keeping OS trash outside `VfsProvider`) and extends [ADR-0160](0160-let-windows-request-consent-for-recycling.md)
- **Date**: 2026-12-07
- **Area**: `helm-platform` / `helm-ops` / `helm-core` / `helm-api` / frontends
- **Related**: [ADR-0025](0025-recoverable-delete-is-os-trash-via-platform.md), [ADR-0160](0160-let-windows-request-consent-for-recycling.md), [ADR-0084](0084-global-undo-is-one-durable-operation-slot.md), [trash-browse-and-restore](../../openspec/changes/archive/2026-12-07-trash-browse-and-restore/proposal.md)

## Context

ADR-0025 established `helm-platform`'s `Trash` port for sending files to the OS
recycle bin / trash without turning OS trash into a `VfsProvider` mount, and
deferred an in-Helm trash browser to a future decision. Users who delete files
with `F8` still had to leave Helm to inspect Trash, restore an item to its
original folder or another pane, or permanently purge items.

Browsing OS trash cannot be modelled honestly as a normal directory listing:
multiple trashed items can share the same display name and original path,
filenames on POSIX can contain non-UTF-8 bytes, Recycle Bin and freedesktop
`.trashinfo` stores have platform-specific identity and metadata rules, and
macOS provides no supported programmatic restore API for Finder Trash.

## Decision

1. **Session-scoped `PaneRoute::Trash` over a platform inventory port (refining ADR-0025).**
   OS trash stays in `helm-platform` outside `VfsProvider`. `TrashInventory`
   streams bounded enumeration batches (`enumerate`) and executes identity-checked
   `restore_item` and `purge_item` calls using opaque platform-minted keys
   (`TrashItemKey`, `v1:...`) and `TrashIdentityProof`. In `helm-core`,
   `PaneRoute::Trash` is a session-scoped route — never persisted in `session.toml`,
   never registered as a `Location`, and bounded to at most 100,000 retained
   newest items with 64-row (max 256) `Query::TrashWindow` pages and bounded
   `TrashCapture` command arguments.
2. **Windows shell inventory, restore, and purge alongside ADR-0160.**
   On Windows, `helm-platform` opens the Recycle Bin with
   `SHGetKnownFolderItem(FOLDERID_RecycleBinFolder)`, binds `BHID_EnumItems`
   (`IEnumShellItems`) on `IShellItem`, and reads original location, deletion
   time, and size via `IShellItem2` (`GetString`, `GetFileTime`, `GetUInt64`
   with `PROPERTYKEY`) on fixed local volumes only (removable and network bins
   are excluded). Recycle, restore, and purge use `IFileOperation`. The adapter
   imports `Win32_Foundation`, `Win32_System_Com`, `Win32_System_SystemServices`,
   and `Win32_UI_Shell` from the existing `windows` 0.61 crate (with
   `Win32_UI_Shell_PropertiesSystem`, `Win32_System_Com_StructuredStorage`, and
   `Win32_System_Variant` enabled on `windows` 0.61 in
   `crates/helm-platform/Cargo.toml`) without adding a new crate. Restore omits
   `FOF_NOCONFIRMATION` so the shell cannot silently overwrite an existing file,
   and tracks any newly recreated missing parent directories via an RAII guard
   so failed restores roll back empty folders they created.
3. **Helm-owned freedesktop Trash 1.0 reader/writer on Linux.**
   Rather than adding another trash-listing crate, `helm-platform` implements
   freedesktop Trash 1.0 directly over `$XDG_DATA_HOME/Trash` and mounted local
   volume topdirs (reporting network mounts as `NotChecked`, never walking
   them). Identity proofs retain the raw `.trashinfo` `DeletionDate` token so
   DST overlap hours match deterministically, while legacy receipts fall back
   cleanly. Cross-filesystem restore refuses with `CrossVolume` instead of
   copy-deleting silently.
4. **macOS Trash browsing is explicitly unsupported with Finder handoff.**
   `TrashInventory` returns `Unsupported { reason, can_open_os_trash: true }` on
   macOS without touching `~/.Trash` or private Finder state, and frontends
   offer **Open Trash in Finder** via `Command::OpenOsTrash` → `SystemOpener`.
5. **Queued no-overwrite restore and fail-closed permanent delete.**
   Restore (`JobRequest::TrashRestore`) and purge/empty (`JobRequest::TrashPurge`)
   run through `helm-ops` with Journal Format 14 payloads (missing payloads fail
   closed on recovery). Restore strictly forbids `Overwrite` / `OverwriteOlder`
   at API validation, conflict resolution, and platform port layers — collisions
   offer only `Ask`, `Skip`, `Rename` (race-free unique candidate validated
   against the mounted destination), or `Fail`. `trash.purge` and `trash.empty`
   always require `confirmed: true` with no setting to bypass confirmation, and
   `trash.empty` refuses when inventory is truncated past 100,000 items.
6. **Delete chords inside Trash always confirm permanent purge.**
   Route dispatch in `helm-core` routes both `file.trash` (`F8` / `Delete`) and
   `file.delete_permanent` (`Shift+Delete` / `Shift+F8`) on `PaneRoute::Trash`
   to `trash.purge` under mandatory confirmation (never bypassing confirmation),
   and routes `F6` (`file.move`) to `trash.restore_to` into the opposite pane.

## Alternatives considered

- **Expose OS trash as a `VfsProvider` mount (`trash://`).** Rejected: breaks
  duplicate names, non-UTF-8 keys, original-path metadata, per-volume source
  diagnostics, and would inherit normal file commands (`F5`, `F8`, `Overwrite`).
- **Allow Overwrite during Trash restore.** Rejected: restoring an old trashed
  file over newer live work is an irreversible data-loss trap; Rename + Skip
  preserve both files safely.
- **Let `F8` purge permanently inside Trash.** Rejected: muscle memory from
  normal panes treats `F8` as recoverable delete; requiring `Shift+Delete` plus
  unconditional confirmation keeps permanence explicit.
- **Scrape macOS `~/.Trash` and `.DS_Store`.** Rejected: `.DS_Store` is an
  undocumented Finder format and moving files out bypasses Finder's Put Back
  metadata and macOS privacy permissions.

## Consequences

### Positive

- Desktop, `helm-tui`, and `helm-cli trash-bin` share identical bounded Trash
  windows, route dispatch, conflict rules, and queued execution (P1–P4).
- Trash never leaks into `VfsProvider`, `Locations`, `session.toml`, or listing
  hot paths (`Workspace::trash()` performs zero I/O).
- No third-party crate was added; Windows uses existing `windows` 0.61 features
  and Linux uses a compact, audited freedesktop implementation.

### Negative

- macOS users cannot browse or restore Trash inside Helm and must use Finder.
- Very large OS trash bins (>100,000 items) show only the newest 100,000 rows
  and disable Empty Trash until reduced or cleared in the OS file manager.
- Linux and macOS native OS paths require testing on native hosts (CI and local
  Windows runs exercise `FakeTrash` plus native Windows Recycle Bin).

### Neutral

- Global Undo (`ADR-0084`) remains unchanged for ordinary file ops; Windows
  fixed-volume Recycle Bin items are now recoverable in Helm via the Trash view.

## References

- Archive: `openspec/changes/archive/2026-12-07-trash-browse-and-restore/`
- Specs: `openspec/specs/trash-browser/spec.md`, `openspec/specs/os-trash/spec.md`,
  `openspec/specs/operation-engine/spec.md`, `openspec/specs/frontend-api/spec.md`,
  `openspec/specs/command-registry/spec.md`, `openspec/specs/workspace-session/spec.md`,
  `openspec/specs/fake-vfs-harness/spec.md`
- Benchmarks: `docs/benchmarks.md` (`helm-cli bench trash-inventory`)

## Amendment (2026-12-21): Windows inventory is read from disk

Decision 2 listed the Recycle Bin through the Windows shell. On a 66,000-item
bin the shell needs about 18 s before it returns its first item, whatever Helm
does afterwards. Helm now reads each volume's `$Recycle.Bin\<SID>` folder and
`$I` records itself, which gave identical items, keys and fields on that bin in
under 5 s, with the newest rows on screen in under 1 s. The shell remains the
fallback wherever a direct read could miss items (redirected known folders,
other file systems, unreadable bin folders). Restore and purge are unchanged.
