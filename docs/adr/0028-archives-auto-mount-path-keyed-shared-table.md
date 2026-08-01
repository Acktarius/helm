# 0028. Archives auto-mount as path-keyed VFS providers on a shared MountTable

- **Status**: Accepted
- **Date**: 2026-08-01
- **Area**: helm-vfs / helm-core / helm-ops
- **Related**: openspec/changes/archive/2026-08-01-phase-4-archives-as-directories/, ADR-0005, ADR-0012, ADR-0015, openspec/specs/archive-provider/spec.md, openspec/specs/vfs-provider/spec.md

## Context

Phase 4 needs archives to behave like directories for browse and ordinary copy.
`MountTable` / `VPath` already modelled `/…/backup.zip/photos`, but Enter ignored
non-dirs, no archive providers existed, and Workspace vs Engine each held a
separate mount-table clone — so a mount on one side was invisible to jobs.

## Decision

- On `nav.enter` / open-in-other-pane, extension-allowlisted archives are sniffed
  (magic confirm); on success a format provider is **mounted at the archive
  file’s absolute `VPath`** on the workspace’s shared `MountedProvider`
  (`Arc<RwLock<MountTable>>`). Engine open MUST use `Workspace::vfs_provider()`.
- Zip and tar(/gz) are full `VfsProvider`s (list/read/write/mkdir/delete/rename;
  `watch=false`; `atomic_publish=true`). Mutations **rewrite-on-commit**: stage a
  replacement archive and atomically replace the blob on the **parent** provider
  (ADR-0012).
- Nested Enter mounts another prefix; parent from an unused archive root unmounts
  that exact mount. `.tar.gz`/`.tgz` are one provider kind.
- Pack / Alt+F5 / 7z / rar were deferred to slice (ii); see ADR-0030 and ADR-0031.

## Alternatives considered

- **Session overlay bypassing MountTable** — rejected: breaks P2; Engine would not
  resolve the same paths.
- **Extract-to-cache then browse LocalProvider** — rejected: not “archives as
  directories”; writeback and disk cost fail the Phase 4 thesis.
- **Explicit mount-only (no Enter)** — rejected: poor TC UX.
- **In-place zip CD mutation without rewrite** — rejected: weaker crash-safety.

## Consequences

### Positive
- Copy in/out is ordinary ops across mounts; no UI special case for extract.
- Shared table makes Enter+F5 one product path for CLI/desktop/TUI.
- Nested archives and compound tar.gz stay one model.

### Negative
- Large-archive rewrite cost on every member write (accepted for slice i).
- While mounted, the exact archive path resolves as archive root — deleting the
  zip *file* from another pane needs leave/unmount first.
- `MountedProvider::capabilities()` is intersection; prefer `capabilities_at`.

### Neutral
- Conformance suite covers zip/tar write caps; fuzz corpus replay is the CI smoke.

## References

- Archive: `openspec/changes/archive/2026-08-01-phase-4-archives-as-directories/`
- Specs: `openspec/specs/archive-provider/spec.md`, `openspec/specs/vfs-provider/spec.md`,
  `openspec/specs/workspace-session/spec.md`
- `docs/MVP-PLAN.md` Phase 4 slice (i)
