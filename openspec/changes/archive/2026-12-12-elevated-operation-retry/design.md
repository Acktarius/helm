## Context

See `proposal.md` — Why. Relevant existing contracts:

- `operation-engine`: per-item failures are recorded with path and reason; jobs end `CompletedWithErrors` by default (`ErrorPolicy::Continue`, the desktop default) or park on a failure under `ErrorPolicy::Ask`, answered with retry / skip / skip-all / abort. Retry is offered only with positive evidence (`RetryProof`) that the failed attempt left no partial effect. Every permanent operation goes through `VfsProvider`; trash is the one documented exception through the `helm-platform` port.
- `queue-ui` / `frontend-api`: parked failures are presented without blocking the workspace, report available decisions with reasons, and are answered by plain-data commands fenced by a generation.
- `queue-persistence`: the queue is journaled; format changes require an explicit transition; restart resumes or rolls back and never presents partial work as complete.
- `os-trash` / ADR-0160: the Windows shell may request UAC consent for recycling; declined consent is terminal for that attempt and never suggests permanent deletion.
- `file-attributes-edit`: `ChangeAttributes` is a job with typed per-item `Unsupported` errors; elevation was an explicit non-goal of that change.
- `ARCHITECTURE.md` §5.5 reserves "elevation (UAC / polkit)" for `helm-platform`; §8.5 requires typed errors, no panics in core, Miri-covered `unsafe`, and stated failure behavior for every operation.

The local provider maps `io::ErrorKind::PermissionDenied` to `VfsError::AccessDenied`. Failures already carry a `FailureIdentity` and a `RetryProof`.

## Goals / Non-Goals

**Goals:**
- Let a user finish a refused local operation with administrator rights without leaving Helm, through two explicit consents (Helm's confirmation of the exact actions, then the OS prompt).
- Keep Helm unprivileged. Elevated code runs only in a short-lived helper that executes exactly the reviewed actions and exits.
- Refuse, rather than follow, any change between review and execution: swapped files, links, junctions, mount points, hard-link tricks.
- Make every outcome typed and auditable: declined, unavailable, expired, refused, per-item success or failure.
- Same behavior from desktop, TUI and `helm-cli` (P2), testable without real elevation (P4).

**Non-Goals:**
- An "admin mode", elevated panes, or running Helm (or a new operation) elevated. Only failed items of an existing job are retried.
- Elevated listing, search, viewing or scanning. Scan failures (a folder Helm could not list) are not eligible.
- Elevation for remote, archive or other non-local providers, network shares (UNC / SMB mounts reached as remote), or Windows device and stream paths.
- Elevated trash. Windows recycling already has shell consent (ADR-0160); Linux trash as root would place files in root's trash.
- Taking ownership, editing ACLs or security descriptors, removing immutable flags, or otherwise forcing access when an administrator is still refused (for example TrustedInstaller-owned Windows files, `chattr +i`, read-only mounts, SELinux/AppArmor denials).
- Pack, split, combine, multi-rename, create-file and import jobs. They can be added later per operation.
- Elevated undo. Elevated effects are an undo barrier.
- macOS in this change (see Decision 9). Organization policy (registry / managed preference) to disable elevation. A persistent elevated daemon or service, ever.

## Decisions

1. **Retry failed items only; never elevate a whole operation.**
   - *Rationale:* The engine already planned the operation, recorded which items failed and why, and holds evidence of what each attempt did. Retrying only those items keeps the elevated surface tiny and reviewable, matches Far Manager's per-operation model, and reuses the existing failure and retry vocabulary.
   - *Alternative rejected:* Running the whole job (or Helm) elevated, as "Run as administrator" or Dolphin's `admin://` do. That runs listing, parsing and UI code with full rights for convenience and makes every Helm bug a privilege bug.

2. **Two entry points, one primitive: a linked `ElevatedRetry` job.**
   - Parked failure (`ErrorPolicy::Ask`): the new decision `RetryElevated` submits a linked elevated job for that one item; the origin job stays parked until the linked job ends. Success completes the item and the origin continues. Declined consent, unavailability or failure re-parks the origin on the same item with a new generation and the typed outcome, so the user can still Skip or Abort.
   - Finished job (`Continue`, the desktop default): the user retries a bounded selection of the job's eligible recorded failures as one linked job. The origin job's state and counts do not change; failure queries report the linked job and its per-item result.
   - *Rationale:* A linked job gives journaling, progress, cancellation, history and audit through existing machinery. The job state set stays closed: the elevated job is `Running` with an "awaiting administrator approval" phase while the OS prompt is open.
   - *Note (added by `history-tab-improvements`, December 2026):* durable failure records and retry links now exist. `Record::FailedItems` (journal format 12) stores each finished job's failed items — source, target and reason, at most 1,000 per job — with the job's total failure count, and it survives restart and compaction. A retry job's `Submitted` record carries `retry_of`; `retried_as` is derived on load. `Engine::retry_failed` already rebuilds a linked job from these records for an ordinary (unelevated) retry. The finished-job entry point here should build on them rather than add a second failure store: select the eligible subset of the recorded items, link the elevated job through `retry_of`, and add the evidence eligibility needs (typed error kind, `RetryProof`, identities) to the failed-item record under a later format version. The record carries its own `version` field for that. Items recorded in format 12, which lack that evidence, would report `EvidenceUnavailable`.

3. **Eligibility is computed from durable evidence, not from the error text.**
   - An item is eligible only when all hold: the error is the typed access-denied kind; the provider is the local provider and the path is on a local volume (not UNC, device or stream syntax); the operation and stage are supported (create folder, copy a regular file, rename or same-volume move, remove a file, remove an empty folder, set attributes on a regular file or folder, and remove the source of a Move whose copy already landed); the attempt's `RetryProof` shows no partial effect (or the stage is exactly source removal after a proven copy); the exact action and identities can be reconstructed from the journal; the setting allows it; and the platform port reports elevation available.
   - Everything else reports a typed ineligible reason, so frontends never offer a control the engine would refuse.
   - Eligibility is evaluated when a job's failures or parked decisions are queried (bounded windows) and never on the listing path. Platform availability is cached per process; it does no file I/O beyond checking the helper's location once.

4. **A manifest of exact actions, bound by a digest on the helper's command line.**
   - Core builds a manifest: format version; 128-bit random nonce; creation time and a 120-second launch deadline; requesting user identity (Windows SID / Linux uid); origin and elevated job ids; and an ordered list of at most 4,096 actions (at most 1 MiB serialized). Each action has a closed kind (`CreateDirectory`, `CopyFile`, `Rename`, `RemoveFile`, `RemoveEmptyDirectory`, `SetAttributes`), absolute local paths, the conflict choice for that item, and identity fingerprints taken by unprivileged Helm just before launch: volume and file id (Windows volume serial + file index; Linux device + inode + mount ID), kind, size, modification time, and link count for sources, the destination parent, and an existing destination when the action replaces it.
   - The review digest returned by dry run and supplied as `--expect-digest` is BLAKE3 over one canonical review record. It contains the origin job ID, requesting user and ordered actions with their kinds, absolute paths, exact attribute values, conflict choices and full fingerprints for every source, destination parent and overwrite target (volume, file ID, kind, size, modification time and link count). It excludes the protocol version, elevated job ID, creation time, nonce and deadline. Apply rebuilds that record and compares the review digest before any consent prompt. A mismatch stops the request. The launch manifest embeds that same record unchanged, without another fingerprint pass, and adds version, elevated job ID, creation time, fresh nonce and deadline. The helper checks a separate BLAKE3 launch digest over the exact manifest bytes delivered over the channel, including the embedded review record.
   - Conflict choice is conservative: a destination is created with no-replace semantics; replacement is allowed only when the original item's conflict decision was overwrite **and** the manifest carries the exact fingerprint of the destination to be replaced. Anything else found at the destination is `DestinationOccupied`.
   - Helm computes the BLAKE3 digest of the manifest bytes and passes the digest (and, on Windows, the channel name and Helm's process id) as the helper's only arguments. The manifest itself travels over the channel. The helper hashes what it receives and refuses any mismatch, an expired deadline, or a second use of the nonce.
   - *Rationale:* Command-line arguments are fixed when the OS creates the elevated process, so the digest is the integrity anchor that a same-user process cannot change after the user consented. BLAKE3 is already in the stack for exactly this kind of guard. No shared secret is needed, because the guarantee is integrity of the reviewed request, not authentication of Helm (see the threat model).
   - *Alternative rejected:* A signed request with an HMAC key. Any key Helm can read, a same-user process can read; it adds machinery without adding protection.

5. **The helper is minimal, handle-based and refuses redirection.**
   - It is a separate binary whose `main` calls `helm_platform::elevation::helper_main`. It links `helm-platform` but not `helm-core`, `helm-vfs`, archive, network or UI code. It reads no environment variables for decisions, ignores its current directory, restricts DLL search to System32 on Windows, and never runs a shell.
   - Path resolution opens each component from the volume root with no-follow semantics and keeps directory handles: Linux `openat2` with `RESOLVE_NO_SYMLINKS | RESOLVE_NO_MAGICLINKS | RESOLVE_NO_XDEV` where available, otherwise per-component `openat(O_NOFOLLOW | O_DIRECTORY)`; Windows opens each component with `FILE_FLAG_OPEN_REPARSE_POINT` and refuses any component that is a reparse point (symbolic link, junction, mount point), then confirms the final path with `GetFinalPathNameByHandleW`. Any link or reparse point anywhere on the path, including the leaf, is refused (`LinkOnPath`).
   - Every fingerprint is re-checked on the opened handle immediately before the mutation; a mismatch is `Changed` and nothing is touched for that item.
   - Mutations are relative to the verified parent handle: `mkdirat`, `renameat2(RENAME_NOREPLACE)`, `unlinkat`, `fchmodat`/`futimens` on Linux; `NtCreateFile` with a root directory handle, `SetFileInformationByHandle` (`FileRenameInfo` with a root directory and `ReplaceIfExists = false`, `FileDispositionInfo`, `FileBasicInfo`) on Windows. File copies stream into a staging name in the verified destination parent, flush, then publish with no-replace (or replace-exact) rename, matching the engine's atomic-publish rule.
   - `SetAttributes` and replace-exact refuse a regular file with more than one hard link (`MultipleHardLinks`), so a link to someone else's file cannot be changed through the user's path. Remove-empty-directory never recurses; the engine's plan already orders children first.
   - On Linux, the no-follow walk can enter a separate local volume at its root. The fingerprint includes the mount ID. A user-writable destination uses unnamed staging and no-replace publication by descriptor. Directory creation uses the parent’s filesystem credentials. Removal, rename of an existing name and replacement return Failed with an explanation when another user can substitute a name in the directory. Linux has no atomic compare-inode unlink or rename, and checking after deletion cannot prevent a wrong deletion. Entries the helper creates are given the owner and group of the destination parent directory, so a retry into the user's home does not leave root-owned files there, and a retry into `/etc` stays root-owned. On Windows, new entries get the elevated token's default owner (the Administrators group) and inherit the parent's ACL, as Explorer's elevated copies do.
   - It processes actions in order, stops at the first channel loss, and exits. It writes no file outside the requested action targets — no logs, outcome files or staging in user-writable locations.

6. **The channel is inherited or first-instance, never a file.**
   - Linux: `pkexec` keeps the helper's standard input and output, so Helm writes the manifest to its stdin and reads framed outcomes from its stdout. `pkexec` clears the environment and sets `PKEXEC_UID`; the helper refuses a manifest whose user does not match it.
   - Windows: `ShellExecuteEx` cannot pass handles to an elevated process. Helm creates a named pipe with a random 128-bit name and `FILE_FLAG_FIRST_PIPE_INSTANCE`, limited to one instance, before launching. The helper connects, verifies with `GetNamedPipeServerProcessId` that the server is the Helm process id from its arguments and that the server's user SID matches the manifest, then reads the manifest.
   - Framed messages are bounded (manifest ≤ 1 MiB, outcome frame ≤ 4 KiB, progress coalesced per 50 ms like engine progress). Cancel and pause are control frames honored at the next chunk boundary; cancel while the OS prompt is still open makes an approved helper exit without acting.

7. **Consent is explicit, per request, and never cached.**
   - Helm's confirmation lists the exact actions (bounded window of 128 with the total) with names escaped for control characters, and states that the OS will ask for administrator approval. Only then is the OS prompt requested.
   - Windows: `ShellExecuteExW` with verb `runas`, `SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC`, absolute helper path. `ERROR_CANCELLED` is `ConsentDeclined`.
   - Linux: `pkexec <absolute helper path> --digest <hex>` with polkit action `org.helm.elevated-retry` whose defaults are `auth_admin` (never `auth_admin_keep`), so every request asks. No polkit agent (for example a headless SSH session without `pkttyagent`) is `ConsentUnavailable`. `sudo` is not used.
   - One OS prompt per request. A selection larger than one manifest is split into consecutive requests, each with its own consent; the dry run reports how many prompts are needed.

8. **The helper must live where only administrators can write.**
   - Helm resolves `helm-elevate` next to its own executable and checks that the helper file and every ancestor directory are not writable by the current user (Windows: owner and DACL deny write to the user and to non-admin groups, as under `Program Files` from the per-machine MSI; Linux: owned by root and not group/other-writable, as under `/usr` from the Debian package). Otherwise elevation is unavailable with `HelperNotProtected`. AppImage, portable and development builds are therefore unavailable by default.
   - *Rationale:* If a same-user process could replace the helper between Helm's check and the OS launch, the user's approval would run that process's code as administrator. A protected location closes that race.
   - Debug builds may enable an unprotected helper only through a compile-time `dev-elevation` feature that release builds never set; it exists for manual development testing.

9. **macOS is deferred.**
   - `AuthorizationExecuteWithPrivileges` is deprecated; `osascript ... with administrator privileges` runs a shell string as root, which reintroduces shell quoting as a security boundary and gives a generic prompt; `SMAppService` daemons need a signed, notarized app, a user approval in System Settings and a registered privileged daemon, contradicting "no persistent elevated process". On top of that, many macOS "Operation not permitted" errors come from TCC (Full Disk Access) or SIP, which root does not bypass.
   - macOS reports `PlatformUnsupported` with a sentence naming Finder as the alternative. A later change can evaluate a signed `SMAppService` helper with an explicit per-request XPC protocol.

10. **Outcomes are typed and audited in queue history; elevated effects are an undo barrier.**
    - Consent outcome: `Approved`, `ConsentDeclined`, `ConsentUnavailable { reason }`, `HelperRefused { reason }` (digest mismatch, expired, user mismatch, malformed), `LaunchFailed { reason }`, `Cancelled`.
    - Item outcome: `Done`, `Changed { what }`, `LinkOnPath`, `MultipleHardLinks`, `DestinationOccupied`, `StillDenied`, `Failed { reason }`, `NotAttempted`, `Unknown`.
    - The elevated job's history entry holds origin job, request digest, action count, consent outcome, timestamps and a bounded per-item window. The audit is a record for the user, stored in the user-writable queue directory; it is not tamper-proof. The OS keeps its own records (polkit/pkexec writes to the system auth log; Windows records consent according to its audit policy).
    - The elevated job records an unavailable-undo barrier ("changed with administrator rights"). Undo never runs elevated.

11. **Crash and restart never relaunch.**
    - If Helm exits during an elevated job, the helper notices the closed channel, finishes or abandons the current atomic step (removing its staging file when it can), and exits. On restart the job is recovered with received outcomes kept and the rest marked `Unknown`; Helm never starts the helper again on its own. The user can request a new retry, which re-derives fingerprints, so already-completed actions are refused as `Changed` instead of being repeated.

12. **Settings and gating.**
    - `safety.offer_elevated_retry` (default `true`). UI label "Offer to retry with administrator rights"; explanation "When Helm is not allowed to change a file, offer to try again with administrator approval. Helm always shows what will change and the system always asks first." Default on because the offer does nothing by itself: acting needs Helm's confirmation and the OS prompt. `false` hides the offer and makes the command refuse with `DisabledBySetting`.
    - The elevation is also unavailable when Helm already runs elevated (Windows full token, Unix effective uid 0) — retrying would change nothing — and when no interactive session exists.

## Threat model

**Assets:** integrity of administrator-protected locations; the meaning of the user's consent (what they approved is what runs); Helm staying unprivileged.

**Trust boundary:** the OS consent prompt and the helper process. Everything Helm does before the prompt runs with the user's rights; everything the helper does runs as administrator / root.

**Adversaries considered:**
- A1 — another program running as the same user (can read and write the user's files, Helm's data and queue directories, and start processes; cannot write protected locations).
- A2 — other local unprivileged users (can create files and links in shared writable folders such as `/tmp` or a world-writable share).
- A3 — hostile content: file names from archives, remote servers or other users (control characters, look-alike names).
- A4 — user error: approving a prompt they did not mean, or approving more than they reviewed.

**Out of scope:** an attacker who is already administrator or root; kernel compromise; A1 controlling Helm's own process (for example by injecting code into it). A same-user attacker who controls Helm can make Helm request anything, just as it can already launch any signed system tool with a UAC or polkit prompt; Helm does not widen that. Helm defends against A1 changing data in transit or at rest, swapping files or binaries, and racing the helper.

| # | Threat | Mitigation |
| - | ------ | ---------- |
| T1 | A1 edits the request between review and execution | Manifest is never stored in a file; digest is fixed in the helper's arguments at launch; helper hashes the received bytes; nonce is single-use; 120 s launch deadline |
| T2 | A1 replaces `helm-elevate` so the user's approval runs attacker code | Helper must be in an administrator-protected location; otherwise `HelperNotProtected`; no environment or working-directory influence; System32-only DLL search |
| T3 | A1/A2 swap a path component for a symlink, junction or mount point after review (TOCTOU) | Handle-relative, no-follow resolution from the volume root; any link or reparse point on the path is refused; fingerprints re-checked on opened handles right before each mutation; mutations relative to verified parent handles |
| T4 | Hard link to a protected file placed where the user's operation will change attributes or replace content | `SetAttributes` and replace-exact refuse files with more than one link; publish by rename replaces the directory entry, never writes into an existing inode |
| T5 | Helper does more than requested | Closed action kinds; no recursion, wildcards, shell or path expansion; at most 4,096 actions; every action needs fingerprints; helper exits after one manifest |
| T6 | Elevated process tricked into writing its own bookkeeping to an attacker-chosen path | No outcome files, logs or staging outside the verified action targets; outcomes go over the channel |
| T7 | Replay of an approved request | Nonce single-use (Helm accepts one connection per nonce and records it); deadline; a fresh request re-takes fingerprints |
| T8 | Named-pipe squatting or impersonation on Windows | Random 128-bit name, first-instance pipe created before launch; helper checks server process id and user SID |
| T9 | Prompt fatigue or surprise prompts (A4) | Only after an explicit action; Helm's confirmation shows exact actions first; one prompt per request; polkit `auth_admin` without keep; never automatic, never retried on decline |
| T10 | Elevation reaching remote or archive data, UNC, device or stream paths | Local provider and local-volume paths only; `\\?\GLOBALROOT`, `\\.\`, UNC and `name:stream` refused when the manifest is built and again in the helper |
| T11 | Hostile names mislead the confirmation (A3) | Confirmation escapes control and bidirectional characters and shows full paths |
| T12 | Elevated privilege persisting | No daemon, service or cached authorization; Helm itself never elevates |
| T13 | Helper killed mid-copy leaving partial data | Atomic staging and publish; a leftover staging file in a protected folder is reported with its location because unprivileged Helm cannot remove it |

## Risks / Trade-offs

- [`trash-browse-and-restore` also modifies `operation-engine` "Every operation goes through the VFS" (adding its Trash exception)] → Whichever change archives second rebases its MODIFIED text onto the other's, keeping both exceptions.
- [With UAC disabled, Windows may approve `runas` without a prompt for an administrator] → Helm's own confirmation remains; the user guide states this.
- [Unsigned Windows builds show "Unknown publisher" in the UAC prompt] → Documented in packaging; signing the helper is part of release signing when it is configured.
- [Standard users see an over-the-shoulder credential prompt and the helper runs as another administrator account] → Ownership follows Decision 5; the manifest still binds the requesting user's SID for the channel check.
- [Administrators can still be refused (TrustedInstaller, immutable files, read-only mounts, mandatory access control)] → Reported as `StillDenied` per item; Helm does not take ownership or change ACLs.
- [Many failures, many prompts] → Up to 4,096 actions per prompt; very large trees into protected folders are better done once with an elevated tool, and the dry run says how many prompts are needed.
- [AppImage and portable builds cannot elevate] → Typed `HelperNotProtected` with a sentence naming the installed packages.
- [Older journals lack the evidence] → Their failures report `EvidenceUnavailable`; no guessing from error text.
- [Linux kernels without `openat2`] → Per-component `O_NOFOLLOW` walk with the same refusal semantics; slower but bounded by path depth.
- [The audit lives in a user-writable directory] → Stated as a user record, not a security log; the OS logs remain authoritative.
