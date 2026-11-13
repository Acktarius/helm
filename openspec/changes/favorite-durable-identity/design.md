## Context

The completed and synced 8b (`workspace-favorites-navigation`) foundation provides stable favorite IDs, transactional favorites with revisions and Undo, typed activation results with missing/disconnected repair, successfully enumerated recents and pick-only resolution. Order 9 (`workspace-tui-redesign`) is complete too. Current stores use the lowest required schema version 2–4, including pairs/presets and dynamic targets; F7 does not change those versions. Source reconciliation and the exact F7 contract are in `design/workspace-refresh/evidence/favorite-durable-identity/README.md` and `contract-freeze.md`. The requirements in `specs/folder-navigation` are additive to this shipped foundation.

Identity code that exists today:

- `helm_vfs::ObjectIdentity([u64; 4])` comes from `local_object_identity` in `crates/helm-vfs/src/local.rs`. On Unix it holds `(dev, ino, birth secs, birth nanos)`. On Windows it is `None`: std's `volume_serial_number`/`file_index` are unstable, and the local provider deliberately avoids an extra open per listed entry. The identity serves session-scoped rename reattachment (`RenameTargetIdentity` in `helm-api`).
- `local.rs` and `local_undo.rs` use `dev`/`ino` fingerprints and `statx(STATX_MNT_ID)` for undo relocation. `trash.rs` holds Linux entries by `(dev, ino, kind)`.

None of these is durable across reboots. `st_dev` is dynamically assigned (btrfs anonymous devices, device-mapper, removable media, macOS mounts), so favorites cannot persist `ObjectIdentity` as it is.

Platform facts that shape the design (checked against the locked crates):

- `helm-platform` is the only crate allowed `#[cfg(target_os)]` branching (`paths.rs` header). It already depends on `windows` 0.61 with `Win32_Storage_FileSystem`, which provides `CreateFileW`, `GetFileInformationByHandleEx(FileIdInfo)`, `OpenFileById`, `GetFinalPathNameByHandleW` and `GetVolumeInformationByHandleW`. `FILE_SUPPORTS_OPEN_BY_FILE_ID` (0x0100_0000) lives in the non-enabled `Win32_System_SystemServices`, so the design uses a documented literal or a feature flag, not a new crate.
- `libc` 0.2.189 provides macOS `getattrlist`, `ATTR_CMN_FILEID`, `ATTR_CMN_CRTIME`, `ATTR_VOL_UUID`, `statfs` and `F_GETPATH`, but not `fsgetpath`. Its `statx` binding is gated to GNU, Android or conditional newer musl (`musl_v1_2_3`); the musl support boundary below is explicit. It also provides `name_to_handle_at`/`open_by_handle_at`, but the latter requires `CAP_DAC_READ_SEARCH`.
- `drives.rs` classifies volumes only as `System`/`Local`/`Network`; there is no removable class.
- Providers expose `to_os_path`, and `VPath::from_os_path` maps back.
- Helm's own staging names are `.helm-staging.*` and `.helm-rename-aside.*`.

## Goals / Non-Goals

**Goals:** follow same-volume renames and moves of local folder favorites, only after an explicit open finds the path missing, and always with confirmation. Report per-platform capability truthfully. Show health from real outcomes with zero I/O while browsing. Keep writes, search and relocation work bounded. Share one core implementation across the CLI, desktop and TUI.

**Non-Goals (design-level):** no identity-first navigation. No filesystem watchers, indexes or background verification. No `CAP_DAC_READ_SEARCH` or other elevation. No change to the `hotlist.toml` v2 schema. No identity for remote, archive, virtual or network-mount routes. No merging of 8b recents or F5 suggestions by identity.

## Decisions

### 1. The path stays authoritative; identity is a local hint used only after an explicit open fails

Activation always opens the stored path first, exactly as 8b does. Identity is consulted only when an explicit activation of a local favorite fails with not-found for the target or an ancestor. A path that exists but now holds a different folder opens normally, and the next capture replaces the recorded identity. Picker open, search, paging, pick-only (F1), startup and store refresh never touch identity.

*Alternative:* resolve identity first on every open (similar to macOS bookmarks). Rejected: it silently redirects users who deliberately replaced a folder, adds I/O to every open, and makes favorites behave differently on different machines.

### 2. Identity and health live in a machine-local sidecar, not in `hotlist.toml`

`<store stem>-state.toml` lives beside the resolved store: the default is `data_dir()/hotlist-state.toml`, and `HELM_HOTLIST_FILE=/x/fav.toml` gives `/x/fav-state.toml`. This pairs the sidecar 1:1 with a store and isolates tests automatically.

The exact v1 TOML value model, high-resolution capture/event ordering, health
epoch fence, native key widths and canonical target digest are frozen in
`design/workspace-refresh/evidence/favorite-durable-identity/contract-freeze.md`
and `sidecar-schema.draft.json`. The store task ships its checked TOML example;
these planning drafts do not claim that a sidecar loader already exists.

Bounds: 10,000 records (8b's favorite limit), 4 MiB per file, IDs within 8b's ID bound, volume ≤ 16 bytes, object ≤ 16 bytes, causes from a closed set. The target digest keeps records bounded even though 8b allows 64 KiB targets. It uses the workspace `blake3` crate that `helm-vfs` already uses, which is a new `helm-core` edge but not a new crate.

Writes use their own `<sidecar>.lock` through the existing OS lock primitive, with a 2-second bounded wait, a unique temporary sibling and atomic replacement. The exact v1 schema and merge rules are frozen in `design/workspace-refresh/evidence/favorite-durable-identity/contract-freeze.md`: health keeps maximum-day events with their paired order/cause, identity captures use a high-resolution completion order rather than a calendar day, and pruning requires a valid loaded favorites revision. A persisted health epoch/enabled fence prevents queued or cross-process events from restoring cleared health; enable starts empty.

Identity transactions hold this same state lock through physical capture and merge, off the workspace lock. This serializes newer unchanged captures against delayed raw results without writing unchanged state or introducing another lock protocol. A stuck capture can starve health writes; those writers retain their two-second wait and nonfatal diagnostic/drop behavior. Changed capture order advances above persisted order even after clock rollback. Health's latest outcome remains the latest durably recorded/coalesced outcome, not exact physical cross-process activation chronology.

Failure policy:

- A malformed or oversized sidecar is renamed once to `<sidecar>.corrupt`, replacing any older copy, and loading starts empty.
- A newer version is left untouched and recording is disabled for the session.
- Lock timeouts and I/O errors drop only that update.

Each case has a separate nonfatal sidecar diagnostic; it never sets the blocking favorites-store diagnostic or disables ordinary favorite mutations.

*Alternatives:*

- Identity and health fields inside `hotlist.toml`. Rejected: every open would bump 8b's revision, which makes open manager drafts conflict, invalidates every process's cache, and churns a hand-editable file users may keep in dotfiles. It would also carry machine-specific IDs into exports and synced copies (F9 must export favorites without them).
- A global `data_dir()` sidecar keyed by a hash of the store path. Rejected: it leaves orphans and makes `HELM_HOTLIST_FILE` isolation implicit.
- Identity in the store and health in the sidecar. Rejected: identity is also recaptured on successful opens, which is the same write-frequency problem.

### 3. Health is three day-granular fields from real outcomes

Each favorite records `last_success` (day), `last_failure` (day), `last_failure_cause` and derived `last_outcome`. Hidden per-event completion ordering disambiguates same-day outcomes and late writers. Merge each event atomically by maximum (local day, order), retaining its paired cause, and derive the latest outcome from those winning events. These bounded ordering fields are not an activity log.

The closed cause set and exhaustive mapping table are frozen in `contract-freeze.md`. Generic `VfsError::Io` retains only a message and always maps to `io_error`; native PermissionDenied and SFTP PermissionDenied preserve `VfsError::AccessDenied`. Only an explicit server rejection becomes `AuthenticationFailed`; generic provider/protocol strings never establish authentication rejection. Cancelled or pending prompts record nothing.

Recording hooks 8b's recent-visit point (a listed navigation generation) and its typed failure paths. Only favorite-sourced activations record; cancellation, stale target, supersession, a same-folder no-op, pick-only and Open once record nothing.

One recorder per workspace coalesces pending updates by favorite ID and keeps a single write in flight, off the workspace lock. A success is skipped when the record already shows success today and the identity is unchanged, so repeated successes cause at most one write per favorite per day. A failure writes when its day or cause changes. `favorites.record_health = false` clears health fields, keeps identity and stops recording.

*Alternative:* a per-visit outcome history. Rejected: favorites must not quietly become an activity log. The bounded hidden ordering fields only keep concurrent merges truthful; they do not retain a history or change the day-granular observations.

### 4. A new `helm-platform` port owns OS identity; core maps routes

The new module `helm_platform::folder_identity` provides:

- `capture(os_path) -> Result<FolderIdentity, IdentityUnsupported>`
- `resolve(recorded_os_path, &FolderIdentity, Budget, CancelToken) -> Resolution`

It follows the existing port pattern: `OsFolderIdentity` for production, and `FakeFolderIdentity` with scriptable volumes, moves, trash placement and delays, plus call counters. Core converts the favorite's local `VPath` to an OS path through the mounted local provider's `to_os_path`. Any other provider kind is "not applicable". A candidate maps back with `VPath::from_os_path` and must resolve to the same local mount. Resolution runs on a dedicated worker, at most one per workspace. The deadline returns a typed timeout even if an OS call is still blocked; that call's late result is discarded, and a second lookup meanwhile returns typed busy.

*Alternative:* extend `VfsProvider`/`ObjectIdentity`. Rejected: `ObjectIdentity` is session-scoped (non-durable `dev`); Windows would need an extra open per listed entry, which the local provider avoids on purpose; and resolve-by-identity is not a VFS operation.

### 5. Per-platform mechanics and honest limits

**Windows (NTFS, ReFS).**

- *Capture.* `CreateFileW(FILE_READ_ATTRIBUTES, share read/write/delete, FILE_FLAG_BACKUP_SEMANTICS)`. Then `GetVolumeInformationByHandleW` must report file system `NTFS` or `ReFS` and `FILE_SUPPORTS_OPEN_BY_FILE_ID`. The path must not be UNC, `\\?\UNC\` or a remote drive type. Then `GetFileInformationByHandleEx(FileIdInfo)` yields the 64-bit serial and the 128-bit file ID. No reuse guard is needed: NTFS file reference numbers carry a sequence number that changes on reuse, and ReFS IDs are 128-bit.
- *Resolve.* Open the nearest existing ancestor of the recorded path. Its serial must equal the recorded serial. `OpenFileById(ancestor, ExtendedFileIdType)` must return a directory. `GetFinalPathNameByHandleW(FILE_NAME_NORMALIZED | VOLUME_NAME_DOS)` gives the path: strip `\\?\` and reject `\\?\UNC\`. Re-express the path under the recorded root spelling when the ancestor's own final path is a prefix; this handles `subst` drives and folder mount points. Finally, reopen the candidate path and compare serial and ID.
- *Limits.* FAT32, exFAT, network shares and mapped drives are unsupported. A removable drive that returns under a new letter is not followed. A cross-volume move is a copy plus delete, which gives a new ID, so the result is not found. `OpenFileById` reaches only the ancestor's volume, which is exactly the confinement rule.

**macOS (volumes with persistent object IDs: APFS, HFS+).**

- *Capture.* `getattrlist(ATTR_CMN_OBJTYPE | ATTR_CMN_FILEID | ATTR_CMN_CRTIME)`. `statfs` must report `MNT_LOCAL` and gives `f_mntonname`. The mount point's `ATTR_VOL_UUID` and `ATTR_VOL_CAPABILITIES` must include `VOL_CAP_FMT_PERSISTENTOBJECTIDS`.
- *Resolve.* From the nearest ancestor, `statfs` must give a mount with the same UUID. Then call `fsgetpath(buf, len, &f_fsid, fileid)` (macOS 10.13+). It is declared `extern "C"` inside `helm-platform` because libc does not bind it; the verified fallback is `open("/.vol/<fsid>/<fileid>")` plus `F_GETPATH`. Normalize a `/System/Volumes/Data/…` result to the firmlinked form when the recorded path used it. Verify file ID, creation time and directory type by path.
- *Limits.* Network volumes, FAT/exFAT and third-party NTFS drivers lack the capability and are unsupported. The same UUID mounted at a different mount point is not followed.

**Linux (local file systems with birth time).**

- *Capture.* `statx(AT_SYMLINK_NOFOLLOW, STATX_TYPE | STATX_INO | STATX_BTIME | STATX_MNT_ID)` must include `STATX_BTIME` and a directory type. `statfs` must give a nonzero `f_fsid` and an `f_type` outside the denylist: network types already recognized by `drives.rs`, FUSE (`0x65735546`) and overlayfs (`0x794c7630`).
- *Resolve.* There is no unprivileged inode→path API, so resolution is a bounded search. Ascend at most 3 missing levels to the nearest existing ancestor. That folder's `f_fsid` must match. Search breadth-first to depth 3, over at most 10,000 entries and at most 500 ms. The search does not follow symlinks and does not cross a mount: `st_dev`, plus `stx_mnt_id` where available, must equal the start folder's. It skips `$XDG_DATA_HOME/Trash`, mount-root `.Trash-<uid>` and `.helm-staging.*`/`.helm-rename-aside.*`. A match means inode and birth time are equal. Two distinct paths matching gives ambiguous; hitting a bound gives not found with limited coverage.
- *Limits.* The search finds renames in place, moves into or out of nearby folders, and ancestor renames up to 3 levels. Anything farther is reported as limited. Locked libc 0.2.189 conditionally exposes `statx` on newer musl via `musl_v1_2_3`; the present musl build without a supported binding reports typed `NoReuseGuard`, including the static TUI binary. No raw syscall ABI or weaker identity is introduced. Newer-musl binding/build support requires explicit verification.

*Alternatives:* macOS bookmark data was rejected. It is an opaque blob of about 0.5 to 1 KiB per favorite (about 10 MiB at 10,000 favorites, against a 4 MiB sidecar), its resolution heuristics may consult other volumes, and cross-platform tests could not use one model. Linux `open_by_handle_at` requires `CAP_DAC_READ_SEARCH`; inotify/fanotify tracking and `locate` databases mean background work or external state, which P1 and Decision 6 exclude.

### 6. Relocation is an offer held by the workspace, confirmed by `hotlist.relocate`

A missing local favorite with a digest-valid identity triggers one resolution. The activation result (spec: folder-navigation) is one of: offered, in trash, not found (with a limited-coverage flag), ambiguous, volume unavailable, volume mismatch, or timed out. The failure is also recorded as `not_found`.

An offer is stored in a workspace-local table under a random 128-bit token. The entry holds the favorite ID, target digest, store revision, candidate OS path and `VPath`, candidate identity, captured destination intent and a 5-minute expiry. A newer activation, removed/changed favorite target, failed candidate verification or timeout invalidates the whole offer. A metadata-only revision change blocks Update through the ordinary revision conflict, while the still-verified Open once right remains until normal expiry. Tokens are opaque and never persisted, so confirmation must use the process that received the offer.

`hotlist.relocate {id, token, choice, expected_revision}` re-captures the candidate by path before acting:

- `update_and_open` performs 8b's revision-checked edit, which returns its Undo token. It then runs normal favorite activation, which records outcome and identity, in the original destination mode.
- `open_once` runs a path activation in that mode, changes nothing in the store and records nothing.
- A stale offer, failed verification or revision conflict returns a typed result with no navigation.
- A metadata-only revision conflict preserves verified Open once until the original expiry; it never grants permission to silently substitute a new revision and update.

The desktop shows the prompt inside the picker as a nested surface that follows 8b's Escape rules. For bindings fired outside the picker (for example F2's per-favorite keys), it opens the picker for the captured pane with the favorite selected.

*Alternative:* a self-contained signed token. Rejected: it needs key management, and offers are meaningless after the process that verified them ends.

### 7. Security boundaries

- The volume key must match at the recorded location. No other volumes are enumerated.
- Every candidate is re-verified by path at offer time and again at confirm time.
- Helm uses no elevation; OS access checks apply. For example, `OpenFileById` fails without access, which yields no candidate.
- Candidates in the trash or in Helm staging areas are never offered.
- Nothing is revealed before an explicit open.
- Every update needs confirmation and a revision-checked edit, and it is undoable.
- The sidecar is treated as untrusted input. A tampered identity can at most propose a same-volume folder the user can already open, and the user must confirm it. Volume keys are not secrets and never appear in API observations.

### 8. Consumers

- **CLI.** `query hotlist` records gain `health` and `identity` fields. `exec hotlist.go` prints the typed outcome, `exec hotlist.relocate` confirms, and `settings` covers `favorites.record_health`.
- **Desktop.** Each picker row shows a secondary health line, the manager shows identity status, and the relocation prompt follows the desktop-overlays spec.
- **TUI.** Order 9's picker shows the same fields and confirmation.
- **Siblings.** F2's quick menu may show health, but that is F2's decision. F3 pairs and group tabs, F6 templated targets and F8 project places record no identity unless those changes adopt this contract. F9 excludes the sidecar from export and import.

## Risks / Trade-offs

- [The Linux `f_fsid` is derived from the device on some file systems, such as xfs, and can change after a reboot] → Only false negatives are possible (no candidate), never a false candidate, because inode and birth time must also match. The support matrix documents it.
- [Cloned disks share a Windows serial and file IDs] → Resolution is confined to the volume at the recorded location, and the user confirms the verified path. The behavior is documented.
- [`fsgetpath` has no libc binding] → A local `extern "C"` declaration with a macOS integration test, and `/.vol` + `F_GETPATH` as the fallback.
- [A blocked OS call on a sleeping or unresponsive disk] → A dedicated worker, a 2-second deadline with a typed timeout, typed busy while the call is stuck, and the workspace lock is never held.
- [Write amplification from frequent opens] → Per-day coalescing and a single writer. Tests count sidecar writes.
- [A synced sidecar or store copied between machines] → The platform tag and volume key mismatch, so identity is ignored and recaptured. Health may reflect another machine. Docs advise excluding `*-state.toml` from sync.
- [Health goes stale after external changes] → It is always worded as a dated past observation, with no live status.
- [8b contracts differ from this plan at implementation time] → Task 1 reconciles IDs, the target encoding, the lock primitive, activation variants and the error mapping before any code.

## Migration Plan

1. The change is purely additive. `hotlist.toml` v2 is unchanged and the sidecar is created lazily. Existing favorites show "identity will be recorded on the next successful open" until opened once, and until then missing favorites use 8b's ordinary repair.
2. Older builds do not know the sidecar and ignore it. A newer-version sidecar is left untouched by older readers.
3. Rollback: remove the feature build. The orphaned `*-state.toml` is harmless and can be deleted; no favorite data depends on it.
4. After the implementation passes, archive and run archive-to-adr for the identity/sidecar decision. ADR-0078's separate-store decision gains a machine-local state sibling.

## Open Questions

- The exact 8b favorite ID format, target encoding, lock primitive and failure types are reconciled in task 1. They do not change the approach.
- Task 1.3 resolved the musl boundary: unsupported binding means typed `NoReuseGuard`, with no new raw syscall implementation.

## Verification

- **Core (FakeFolderIdentity, FakeVfs).**
  - Offer, trash, ambiguous, volume-mismatch, volume-unavailable, timeout, busy and stale-token paths.
  - Digest invalidation after an edit.
  - Counters prove zero identity, sidecar and provider calls for picker open, search over 1,000 favorites, paging and pick-only.
  - At most one capture per save or activation, and at most one success write per favorite per day.
  - Monotonic merge under interleaved writers, pruning only against a valid revision, and corrupt/newer/oversized sidecars.
  - Setting-off clearing.
- **Platform integration.** Real renames and moves on NTFS (Windows CI), APFS (macOS CI) and ext4 (Linux CI). FAT/exFAT reasons where an image can be mounted, otherwise the unsupported reason is tested with the fake, and the gap is stated.
- **CLI.** A `helm-cli workspace` loop: add, rename on disk, `hotlist.go` (offer), `hotlist.relocate` (update_and_open). It asserts the new target in `query hotlist`, the listing contents, Undo restoring the old target, and `open_once` leaving the revision unchanged.
- **Desktop and TUI.** Native desktop acceptance on Linux (Playwright/WebKitGTK) and the TUI binary. On Windows and macOS, desktop coverage is the CLI loop plus platform tests, and this is stated.
- **Measurement.** Identity capture cost per successful open and resolution time are measured on the reference hardware and recorded in the evidence. The proposed targets are ≤ 2 ms p95 capture and ≤ 50 ms p95 open-by-ID resolution. They are not P1 gates.
