## Why

After `workspace-favorites-navigation` (8b), a local favorite is still only a path: renaming `Projects` to `Work`, or moving a folder on the same disk, turns the favorite into a dead end that the user must find and repair by hand. The picker also cannot say whether a favorite worked last time without probing the disk, which P1 forbids during search. Recording a file-system identity and the outcome of explicit opens lets Helm offer "Moved to X — update favorite?" and show truthful health, without background work.

## What Changes

- Record a machine-local **file-system identity** for a local folder favorite when it is saved, and refresh it when the favorite is successfully opened: Windows volume serial plus NTFS/ReFS file ID; macOS volume UUID plus file ID and creation time; Linux filesystem ID plus inode and birth time. Unsupported volumes (FAT/exFAT, network, FUSE/overlay, file systems without birth time on Linux) get an explicit "does not follow moves" status and no identity.
- When an explicit open of a local favorite fails because its path is missing, run a bounded lookup on the **same volume only**: open-by-ID on Windows and macOS, and on Linux a bounded search near the old location. A unique verified candidate is offered as **"Moved to X — update favorite?"** with Update and open, Open once, and Cancel. Helm never rewrites a favorite silently, never probes when the picker opens or during search, and never follows an identity onto a different volume or into the Trash, the Recycle Bin, or Helm's internal staging areas.
- Confirming Update goes through 8b's revision-checked, undoable favorite edit. The command re-verifies the candidate before it writes anything.
- Record **health** from the outcomes of real favorite activations: the day of the last successful open, and the day and typed cause of the last failure. The picker and the manager show it from memory. Cancelled, superseded, stale-target and pick-only activations record nothing.
- Store identity and health in a versioned, bounded, machine-local **sidecar** beside the favorites store (`hotlist-state.toml`). The sidecar is keyed by favorite ID and merged monotonically under its own lock. It never changes the `hotlist.toml` revision, and it is never exported, imported or synced with favorites.
- Add the typed setting `favorites.record_health`, default true. Turning it off clears the recorded health and stops recording. Identity is not an activity record, so it is kept.
- Add a relocation outcome to shared activation, a `hotlist.relocate` confirm command, and health/identity-status fields to favorite observations. Update the CLI, desktop and TUI consumers, schemas and snapshots together. This is additive to 8b's wire shapes; there is no **BREAKING** store change, because `hotlist.toml` v2 is untouched.

## Capabilities

### New Capabilities

- `folder-identity`: per-platform capture, confinement and bounded resolution of local folder file-system identity through an injectable platform port, with a stated support matrix and typed unsupported reasons.

### Modified Capabilities

- `hotlist-store`: machine-local favorite state sidecar (identity bound to a target digest, bounded health, schema/limits/merge/lock, corruption and version handling, pruning, never exported).
- `folder-navigation` (introduced by 8b): activation records favorite outcomes and offers a confirmed relocation for missing local favorites; picker open, search and pick-only stay free of I/O.
- `frontend-api`: health and identity-status fields on favorite observations, the relocation activation outcome and the confirm arguments, with snapshots.
- `command-registry`: `hotlist.relocate` with a frozen schema and availability.
- `desktop-overlays`: health display in the picker and manager, and the relocation prompt on explicit open.
- `settings-store`: the `favorites.record_health` setting.
- `helm-tui`: the terminal picker shows health and presents the same relocation confirmation.

## Impact

- **Code:** `helm-platform` (new `folder_identity` port with an OS implementation and a Fake, using only APIs from dependencies it already has: `windows` 0.61 `Win32_Storage_FileSystem`, `libc` 0.2 on Unix, plus one `fsgetpath` FFI declaration on macOS because libc does not bind it); `helm-core` (sidecar store, outcome recording, relocation lookup off the workspace lock, confirm command; a new `helm-core` → workspace `blake3` edge for target digests, which adds no third-party crate); `helm-api` (observation and outcome shapes); `apps/helm-cli` (grammar, `query hotlist` output, product loop); desktop gateway, picker and manager; TUI picker from order 9.
- **Docs and config:** `docs/user-guide.md`, `docs/running-helm.md`, the `hotlist-state.toml` example and schema beside `hotlist.toml.example`, the settings example, and the platform support matrix. API/catalog/insta snapshots and generated TypeScript are updated.
- **Dependencies:** starts after 8b (`workspace-favorites-navigation`) and order 9 (`workspace-tui-redesign`) complete and sync. It consumes 8b's favorite IDs, target encoding, store lock primitive, revision-checked edit/Undo, activation results, repair states and pick-only resolution. No other change is required.
- Planning-time product e2e was `notApplicable` while this change contained only planning artifacts. The implementation now has real Windows/Linux CLI, Linux desktop and Linux PTY evidence in the [coverage index](../../../../design/workspace-refresh/evidence/favorite-durable-identity/coverage.md). Final verification and the current formal product loop are complete; independent Grok 4.7 integration/security review is READY and the change was archived on 2026-11-15. Native macOS execution and measurements are skipped by explicit user waiver, not passed.

## Non-goals

- Identity for remote favorites (saved-connection references) is out of scope. 8b's connection IDs already keep them durable, and SFTP/SMB offer no portable object identity.
- Identity for archive, virtual and network-mount routes, and for entry kinds added by `favorite-places` or `favorite-dynamic-targets`.
- Following a volume to a new drive letter or mount point.
- Detecting that a still-existing path now holds a different folder. The path stays authoritative.
- Relocation inside destination fields (`favorites-as-destinations`), `@alias` paths (`favorite-alias-paths`) or project places.
- Background health checks, automatic removal, and cross-device identity.

## Decision record

This change is recorded as [ADR-0136](../../../../docs/adr/0136-favorite-observations-live-in-a-machine-local-sidecar.md) (machine-local observations, amending ADR-0078) and [ADR-0137](../../../../docs/adr/0137-favorite-identity-is-an-explicit-confined-relocation-hint.md) (explicit, confined identity-based relocation).
