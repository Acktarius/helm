## Why

Helm shows where a link points (Properties, `file-information`) and the in-flight `jsonl-viewer-and-link-targets` change adds going to a link's target, but Helm cannot create a link. Every file manager Helm is compared with can: Total Commander (`Ctrl+Shift+F5` for shortcuts), Far Manager (`Alt+F6`), Midnight Commander (`Ctrl+X S` / `Ctrl+X L`), Double Commander, Directory Opus and yazi. Developers use links daily (shared config, build output folders, deduplicated data), and today they leave Helm for a shell to make one. The roadmap's December 2026 review lists this gap (`docs/roadmap.md` §8, `link-creation`).

## What Changes

- **Create link command (`Ctrl+Shift+F5`).** `file.create_link` makes one link per item in the active pane's chosen set (selection, else the cursor item). Each link is placed in the opposite pane's folder under the target's name. A single target may get a caller-supplied name.
- **Three kinds.** `symlink` (symbolic link; the default), `hardlink` (regular files on the same volume) and `junction` (Windows only, local folders only). Kinds a provider cannot create are refused with a typed reason.
- **Relative or absolute symbolic links.** Symbolic links store either an absolute target or a target relative to the link's folder, computed lexically. Absolute is the default. Hard links and junctions have no target text and reject the option.
- **Provider capabilities.** `VfsProvider` gains optional link creation and guarded link removal, with one capability flag per kind. Local: all three kinds where the platform has them. SFTP: symbolic links, plus hard links when the server advertises the `hardlink@openssh.com` extension. Archives and other read-only providers: none.
- **Clear refusals.** Windows symbolic links without Developer Mode or the create-symbolic-link privilege, hard links across volumes, links whose target and destination are on different providers, links to an unsupported file system, and kind mismatches (hard link to a folder, junction to a file) each produce a typed refusal with a fix in plain words. Helm does not elevate.
- **Job, not an immediate call.** Link creation is a `CreateLinks` job in the operation queue, like New folder. It uses the conflict policy, journal, failure handling and global Undo.
- **No silent replacement.** An occupied link name follows the job's conflict policy with Ask, Skip, Rename or Fail. Overwrite and Overwrite-older are refused for link jobs.
- **Undo removes the link.** A new undo effect removes only the created link node, guarded by its recorded identity, and never follows the link. Hard-link removal also requires that the file still has another name. Where the provider cannot prove link identity (SFTP, platforms without strong local identity), the job ends with a plain "Undo unavailable" reason.
- **Headless first.** `helm-cli link` (with `--json` and a side-effect-free `--check`) and the workspace session drive the same command. A `LinkOptions` query tells frontends which kinds are available for the chosen set before anything is created.
- **Frontends and docs.** A Create link dialog in the desktop and the TUI, a desktop context-menu entry, palette discoverability, and updates to the user guide, TC migration notes and `running-helm.md`.

No new user-facing setting. The kind and the target form are dialog and command arguments.

## Capabilities

### New Capabilities

- `link-creation`: the create-link command, the kinds, target forms, naming, chosen-set and destination rules, typed refusals, the `LinkOptions` query, the frontend dialog and the `helm-cli link` surface.

### Modified Capabilities

- `vfs-provider`: optional per-kind link creation with path-honest capability flags, and guarded link removal that never follows a link.
- `local-provider`: platform link creation (POSIX `symlink`/`link`; Windows symbolic links, hard links and staged junctions) with typed privilege, volume and file-system refusals.
- `sftp-provider`: symbolic link creation and negotiated `hardlink@openssh.com` hard links.
- `operation-engine`: `CreateLinks` joins the jobs list, with its plan, lifecycle and undo-effect rules.
- `operation-undo`: link creation is a reversible effect whose inverse removes only the link node.
- `conflict-policy`: link jobs never replace an occupant; Overwrite policies are refused at submission.
- `keymap`: `Ctrl+Shift+F5` binds `file.create_link`.
- `fake-vfs-harness`: `FakeVfs` models link nodes, per-kind capabilities and link refusals for deterministic tests.
- `frontend-api`: additive `file.create_link` arguments, `LinkOptions` query, link capability flags and the new undo descriptor, snapshot-guarded.

## Impact

- `crates/helm-vfs`: `LinkKind`, `LinkTarget`, `VfsProvider::create_link` / `remove_link_guarded`, `Capabilities` flags, `VfsError::PrivilegeRequired`, Local/SFTP/Mounted/archive implementations, conformance tests.
- `crates/helm-platform`: Windows junction reparse data, staged junction publish and the symbolic-link privilege probe. Two extra feature flags on the existing `windows` 0.61 crate (`Win32_System_IO`, `Win32_System_Ioctl`); no new third-party crate.
- `crates/helm-ops`: `JobRequest::CreateLinks`, plan and runner, `UndoEffect::LinkCreated` (versioned journal wire), reverse planning.
- `crates/helm-testkit`: FakeVfs link nodes and faults.
- `crates/helm-core`: `file.create_link` command, `LinkOptions` query, `default.toml` binding, registry and keymap snapshots.
- `crates/helm-api`: additive command arguments, query, capability flags and undo descriptor; schema snapshot.
- `apps/helm-cli`, `apps/helm-desktop`, `apps/helm-tui`: `link` subcommand and workspace command, Create link dialog, context menu.
- Docs: `docs/user-guide.md`, `docs/tc-migration.md`, `docs/running-helm.md`, `docs/tech-stack.md` (feature flags), `docs/roadmap.md`, `docs/ARCHITECTURE.md` §7.1 row; ADR for the link-creation and link-undo contract.

## Decision record

[ADR-0192](../../../../docs/adr/0192-queue-link-creation-and-guard-undo-by-node-identity.md) records the provider and Undo contract.
