## Context

See `proposal.md` — Why. Helm already has the parts a link command sits on:

- `VfsProvider` with path-honest capabilities through the mounted facade, optional operations that default to `Unsupported` (fast copy, `metadata_no_follow`, `set_attributes`), and `VfsError::CrossDevice`.
- The operation engine's job model (lifecycle, journal, conflict policy, parked Ask, failure decisions) and global single-step Undo with semantic `UndoEffect`s (`Created`, `Relocated`, `Replaced`, `Trashed`) guarded by strong proofs on Linux and Windows NTFS (ADR-0150).
- Link-aware reads: `LocalProvider` lists symlinks as symlinks, deletes a symlink as a link, and offers strict no-follow metadata. `file-information` shows link targets; `jsonl-viewer-and-link-targets` (in flight) opens a link's target in the opposite pane.
- `russh-sftp` 2.1.2, already in the tree, exposes `symlink` and `hardlink` (the latter only when the server advertises `hardlink@openssh.com`).

Nothing creates a link. This change adds that one operation end to end, without touching the listing path.

## Goals / Non-Goals

**Goals:**

- One command, three kinds (symbolic link, hard link, junction), driven identically from desktop, TUI, workspace session and `helm-cli`, with `--json` output (P2).
- Honest capability reporting: a kind is offered only where the provider implements it, and a runtime refusal (privilege, volume, file system) is typed and explains the fix.
- No silent replacement, and an Undo that removes exactly the link it created and never what the link points to.
- Zero extra work on the listing path (P1). All link checks run on request, at dialog open or at job execution.

**Non-Goals:**

- Windows `.lnk` shortcuts, macOS aliases and `.desktop` files. These are shell objects, not file-system links. TC's older shortcut command is not reproduced.
- Elevation. When Windows refuses a symbolic link for lack of privilege, Helm explains and stops. Routing that refusal into the proposed `elevated-operation-retry` change is a possible follow-up, not part of this change.
- Dangling links. The target is always an existing chosen item. A free-text target field (for example, linking to a path that does not exist yet) is deferred.
- Editing or retargeting an existing link, converting a link into a copy, and repairing links after a move (roadmap R29).
- Mount points and volume mount folders, Windows directory symbolic links to UNC paths, and hard links on network shares mounted by the OS. These are attempted as ordinary local calls and refused by the OS with a typed error if unsupported. They are not designed for or tested.
- Copying links as links during Copy/Move. Copy behaviour for existing links is unchanged.
- A setting for the default kind or target form. The kind defaults to symbolic link and the target form to absolute. A remembered default can be added later if users ask; it would follow `docs/settings-ux.md`.

## Decisions

1. **Link creation is a queued job (`JobRequest::CreateLinks`), not an immediate call.**
   - *Rationale:* `operation-engine` makes every mutating file operation a job, and link creation needs what jobs already provide. A multi-item selection is one cancellable user action. Occupied names park on Ask through the conflict command path. The journal is what arms the global Undo slot. On SFTP each item is a network round-trip that must not block the UI. One link is a single system call, so the job finishes almost at once. The queue shows it the way it shows New folder.
   - *Alternative rejected:* an immediate workspace call. It would need its own collision prompt, undo bookkeeping and remote-latency handling, duplicating the engine and breaking the rule that the UI never blocks on I/O.

2. **New optional provider operations with one capability flag per kind.** `VfsProvider::create_link(link: &VPath, kind: LinkKind, target: &LinkTarget) -> Result<LinkCreated>` and `remove_link_guarded(link: &VPath, guard: &LinkGuard) -> Result<()>`, both defaulting to `Unsupported`, with flags `create_symlink`, `create_hardlink` and `create_junction`. `LinkTarget` carries the target's provider path plus, for symbolic links, the exact target text to store. `LinkCreated` returns the `LinkGuard` (node identity and, for symbolic links and junctions, the stored target) when the provider can prove identity, else `None`.
   - *Rationale:* matches the optional-operation pattern already used for fast copy and attribute mutation. The engine stays provider-blind (`operation-engine`: every operation goes through the VFS), and the mounted facade stays path-honest. A flag means "implemented and conformance-tested". Runtime conditions such as privilege or file system are typed per-item refusals, because they vary per call and cannot be known without I/O.
   - *Alternative rejected:* `write` with a special "link" payload. It would blur the atomic-publish contract and give providers no way to declare per-kind support.

3. **The target and the link must be served by the same provider instance.**
   - *Rationale:* a symbolic link's text is interpreted by the system that holds the link. A local path stored on an SFTP server (or the reverse) points nowhere. A hard link must share a volume, and a junction must be local. The engine compares the mount resolution of the target and the link folder and refuses a mismatch as `InvalidInput` ("The link and its target must be on the same computer or connection"). It never stores a path from another provider.

4. **Absolute targets by default. Relative targets are computed lexically.**
   - *Rationale:* Total Commander and Windows tools create absolute links, which survive moving the link alone. Relative links (MC `Ctrl+X V`, `ln -sr`) survive moving the whole tree and are requested explicitly with `target_form = relative`. The relative path goes from the link's parent folder to the target. It is computed from the two provider paths as Helm addresses them, without resolving intermediate links, so the result matches what the user sees in the panes. On Windows, a relative target across different volumes is impossible and is refused with "Use an absolute target for a link on another drive". Hard links and junctions store no target text. A `target_form` on them is refused as invalid input rather than silently ignored.

5. **Kind rules are checked in the plan, before any mutation.**
   - Hard link: the target must be a regular file and not a link, and on the link's volume. Cross-volume fails as `CrossDevice`, and the engine never falls back to copy for link jobs, unlike rename.
   - Junction: Windows `LocalProvider` only. The target must be a local directory and not a link. The stored target is always the absolute local path. Junctions may cross local volumes, as Windows allows.
   - Symbolic link: any existing target kind. On Windows the directory flag comes from the target's kind (following one level for a link target, as ordinary metadata already does). Helm requests unprivileged creation and maps `ERROR_PRIVILEGE_NOT_HELD` to `VfsError::PrivilegeRequired`.
   - A hard link or junction whose target is itself a link is refused. Platform behaviour there differs (Linux links the link node, Windows may follow), and guessing is unsafe.

6. **Native no-replace creation. Junctions are staged.**
   - *Rationale:* `symlink(2)`, `link(2)`, `CreateSymbolicLinkW`, `CreateHardLinkW` and SFTP `SYMLINK`/`hardlink@openssh.com` all fail on an existing name. The collision check at write time is the system call itself, so there is no time-of-check gap (`conflict-policy`: pre-scan is not authoritative). A junction takes two steps (create an empty directory, then set the mount-point reparse data). Helm does both under a journal-tagged hidden staging name and then renames into place without replacement. A crash or failure therefore never leaves a half-made junction, or an empty folder, at the final name. The staging artefact is removed by exact tag, as existing recovery already does.

7. **Ask, Skip, Rename and Fail only. Overwrite is refused at submission.**
   - *Rationale:* replacing an occupant with a link destroys or hides data, the safe form needs backup-and-restore machinery, and no reference tool offers it in its link dialog. A `CreateLinks` job submitted with Overwrite or Overwrite-older is rejected with a typed invalid-policy error before it is queued. On Ask, the parked decision set excludes overwrite. Rename uses the existing deterministic rename resolution, and named resolution (`resolve-named`) works unchanged. Replace-with-link is deferred.

8. **A dedicated undo effect that removes only the link node.** `UndoEffect::LinkCreated { link, kind, guard }` (versioned journal wire, additive).
   - *Rationale:* the existing `Created` proof covers content, which is the wrong guard for links. Editing a hard-linked file through its other name changes that content, but removing the second name is still safe. Reversal checks, in one provider call (`remove_link_guarded`), that the path is still a link of the recorded kind with the recorded node identity. For a symbolic link or junction it also checks the stored target. For a hard link it checks that the file still has at least two names, so Undo can never delete a file's last name. The link is removed as a node: `unlink`, `DeleteFileW`/`RemoveDirectoryW` on the reparse point, or SFTP `REMOVE`. Removal is never recursive and never follows the link.
   - Local Linux and Windows NTFS provide node identity (ADR-0150). SFTP has no node identity, so SFTP link jobs record an unavailable-undo barrier: "Undo is not available for links on a remote connection. Delete the link to remove it." Other local platforms and file systems follow whatever identity support the local provider already reports, and record the barrier without it. Inferring identity from name and target text would violate `operation-undo` ("MUST NOT … infer identity from a filename").

9. **`LinkOptions` is a bounded, side-effect-free query.**
   - *Rationale:* frontends should not offer a kind that cannot work, and the user should read the Windows privilege explanation before choosing (`docs/settings-ux.md` rule 3, "show the effect before it matters"). The query takes the chosen set and the opposite folder. For each kind it returns `available`, `unavailable { reason }` or `partial { incompatible_count }`. It inspects at most the first 1,024 chosen items with no-follow metadata; beyond that it reports `checked_items` and leaves the remainder to the job's per-item checks. The Windows symbolic-link probe reads the process token privilege and the Developer Mode registry value and creates nothing. The probe is advisory: the job still maps the real refusal. The query runs outside the workspace and listing locks, like Properties metadata.

10. **Binding: `Ctrl+Shift+F5`.**
    - *Rationale:* Total Commander binds `Ctrl+Shift+F5` to creating links for the selected files. Since TC 8 this opens its Create Symbolic Link dialog with a hard-link option; before that, it created `.lnk` shortcuts. A docs task checks this against TC's current keyboard reference before the binding ships. The chord is free in Helm's default map, sits beside `F5` Copy as in TC, and needs no §7.2 deviation. The terminal variant adds no `Ctrl+X` prefix chords (MC's `Ctrl+X S` / `Ctrl+X L`), because `Ctrl+X` is already bound to cut and dock history, and a prefix would shadow those. TUI users reach the command through `Ctrl+Shift+F5` where the terminal delivers it, and through the command palette.

11. **Dialog defaults come from the options query, not from a setting.** The command's `kind` argument defaults to `symlink`. The dialog preselects symbolic link. On Windows, when the options query reports symbolic links unavailable, it preselects junction if every chosen item is a local folder, or hard link if every chosen item is a regular file on the destination's volume. Otherwise it keeps symbolic link selected and shows the reason. For a single item, the dialog shows an editable link name. For several, it shows a count and the destination.

## Risks / Trade-offs

- [Undo of a junction or a directory symbolic link deleting the target's contents] → Link removal is a dedicated provider call that refuses anything other than a link node of the recorded kind and identity, and never uses recursive delete. Conformance tests assert that the target tree is byte-identical after Undo, including when the link was replaced by a real directory with the same name.
- [OpenSSH's `sftp-server` reads the `SSH_FXP_SYMLINK` arguments in the reverse order from the SFTP draft] → `russh-sftp` sends `linkpath` first. Against OpenSSH that would try to create the link at the target's path, which fails because the target exists. The in-process SFTP fixture cannot show this. The provider uses the OpenSSH argument order when the server's SSH banner identifies OpenSSH, and the draft order otherwise. Before the SFTP `create_symlink` flag is turned on, a task verifies both orders against a real OpenSSH server and records the result. If that check cannot run, the flag stays false and the gap is stated in the docs.
- [Windows CI without Developer Mode cannot run symbolic-link conformance] → The local conformance test checks the privilege probe and, when creation is unavailable, asserts the typed `PrivilegeRequired` refusal instead and records the skip. Hard-link and junction tests run everywhere on NTFS.
- [Relative targets computed lexically differ from the physical path when a pane folder is reached through a link] → Documented in the user guide, and the dialog shows the exact text that will be stored before submission.
- [Hard link Undo after the original name was deleted] → The two-names guard refuses, the link remains, and the reason says why. This is the intended safe outcome.
- [`LinkOptions` on a slow network folder] → Off-lock and bounded to 1,024 no-follow probes. The dialog opens immediately with "Checking…" and the job re-checks anyway.
