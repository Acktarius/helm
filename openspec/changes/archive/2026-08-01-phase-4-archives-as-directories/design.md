## Context

`MountTable` / `MountedProvider` / `VPath` already model `/…/backup.zip/photos` as longest-prefix mounts. Ops copy is streaming `read`→`write` across one `Arc<dyn VfsProvider>`. Gaps: no archive providers; `nav.enter` is directory-only; workspace and engine each hold a **separate** mount table clone (`Workspace` owns `MountTable`; CLI/`Engine::open` builds `MountedProvider::platform_local()`), so dynamic mounts on one side would be invisible to the other; `MountedProvider::capabilities()` returns the first mount only.

## Goals / Non-Goals

**Goals:**

- Auto-mount zip/tar/tar.gz on Enter; browse and copy in/out via ordinary jobs.
- Rewrite-on-commit atomic publish for archive mutations (ADR-0012).
- Shared mount state so workspace navigation and the operation engine see the same mounts.
- Fuzz skeleton; never panic on malformed archives.
- Nested archive Enter; trash-in-archive = member delete.

**Non-Goals:**

- Pack job / Alt+F5; 7z/rar; encrypted archives; extract wizards (slice ii / later).
- Changing `FileType` so archives look like dirs on the parent listing.
- Provider fast paths (reflink, etc.).

## Decisions

1. **Shared mount table for workspace + engine**  
   Wrap mounts in `Arc<RwLock<MountTable>>` (or equivalent). `Workspace` and the `VfsProvider` passed to `Engine::open` share that Arc. Enter mounts into the shared table; unmount removes when no tab cwd remains under the prefix.  
   *Alternatives:* session-side overlay (rejects P2 — engine wouldn’t resolve archive paths); extract-to-cache (rejects Phase 4 thesis).

2. **Path-keyed mounts at the archive file’s `VPath`**  
   Mount point = absolute path of `backup.zip`; members resolve as longer prefixes. Nested archives add another mount at the inner file path.

3. **Sniff: extension allowlist + magic on Enter**  
   Allowlist for candidacy; magic confirms `Zip` / `Tar` / `TarGz`. Bad magic → typed actionable error, no mount left behind.

4. **Providers: `ZipArchiveProvider` / `TarArchiveProvider`**  
   Hold parent provider + archive file path for rewrite. Caps: list/meta/read/write/mkdir/delete/rename; `watch=false`; `atomic_publish=true` via rewrite-on-commit (stage replacement archive, atomic-replace blob on parent). Password/exotic features → Unsupported.

5. **`capabilities` for mixed tables**  
   Prefer path-scoped query (`capabilities_at(path)` on the shared mounted facade) used where coarse flags matter. Pathless `VfsProvider::capabilities` on the facade returns the **intersection** of currently registered mounts (never claim watch when any mount lacks it). Listing already resolves per-path in `open_session` — archive sessions get the archive provider’s caps directly.

6. **`nav.enter` / open-in-other-pane**  
   If cursor row is a directory → existing behavior. Else if extension allowlisted → sniff → mount → navigate to archive root. Plain files remain no-op. Parent from archive root → parent dir + unmount-if-unused.

7. **Trash in archive**  
   Member delete through provider `delete`, not OS trash (`to_os_path` Unsupported).

8. **Crates**  
   `zip`, `tar`, `flate2` per tech-stack. Fuzz via `cargo-fuzz` + in-repo corpus; CI: bounded PR smoke, fuller nightly optional.

9. **Conformance**  
   Extend ADR-0015 suite over zip/tar providers (with temp parent) for declared write caps.

## Risks / Trade-offs

- [Risk] Shared `RwLock` mount table contends with listing/ops → Mitigation: short critical sections (clone Arc provider out of lock); mounts rare vs list/read.
- [Risk] Large-zip rewrite cost on every member write → Mitigation: accept for MVP; batch later if needed; document.
- [Risk] Engine opened before workspace with divergent mounts → Mitigation: frontends MUST open engine with the workspace’s shared provider (desktop/TUI/CLI workspace path); one-shot CLI without workspace keeps platform_local-only (no archive enter).
- [Risk] Fuzz CI time → Mitigation: bounded smoke on PR; nightly extended.
- [Risk] Nested depth / mount leaks → Mitigation: unmount when unused; tests for nested enter/leave.

## Migration Plan

- No data migration. Frontends that attach an engine must pass the shared mounted provider from the same mount table the workspace uses (adjust desktop/TUI/CLI workspace open if they currently diverge).
- Rollback: revert change; no on-disk format change beyond user archives themselves.

## Open Questions

None for slice (i) — pack/7z/rar deferred to slice (ii) by proposal.
