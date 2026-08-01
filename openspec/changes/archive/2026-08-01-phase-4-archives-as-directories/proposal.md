## Why

Phase 4 proves the VFS mount abstraction: archives must behave like directories for daily browse and transfer. MountTable/`VPath` scaffolding exists, but Enter still ignores non-dirs, no archive providers exist, and copy cannot land inside a zip/tar. Without this slice, “archives as directories” remains aspirational and Phase 5 remotes inherit an unproven mount story.

## What Changes

- Auto-mount zip / tar / tar.gz(tgz) on `nav.enter` / Ctrl+PgDn after extension allowlist + magic sniff; path-keyed `MountTable` entries; unmount when no tab cwd remains under the prefix.
- `ZipArchiveProvider` and `TarArchiveProvider` implementing `VfsProvider` (list/read/write/mkdir/delete/rename; no watch); mutations rewrite-on-commit with atomic replace of the archive blob on the parent provider.
- Nested Enter into archives inside archives; compound `.tar.gz` as one provider.
- Fix `MountedProvider::capabilities` to reflect the **resolved** mount.
- Trash inside an archive deletes the member (not OS trash).
- Fuzz skeleton (`cargo-fuzz` + corpus) for zip/tar parse; malformed input never panics.
- Product loop via workspace/`helm-cli`: enter → ls → copy out → copy in → parent out.

**Not in this change (slice ii):** pack job / Alt+F5, 7z, rar/`unrar` feature flag, extract wizards, encrypted archives.

## Capabilities

### New Capabilities

- `archive-provider`: sniff (extension + magic), zip/tar(/gz) providers, rewrite-on-commit publish, mount lifecycle helpers used by workspace enter, nested mounts, trash-as-member-delete.

### Modified Capabilities

- `vfs-provider`: `MountedProvider` capabilities MUST come from the resolved mount; dynamic archive mounts are first-class MountTable entries (path-keyed under the archive file’s `VPath`).
- `workspace-session`: `nav.enter` / open-in-other-pane MUST enter allowlisted archives after successful sniff+mount (not directory-only no-op); parent-out from archive root unmounts when unused; failed magic yields an actionable error without leaving a mount.
- `ci-reliability`: bounded archive fuzz smoke in CI (plus fuller nightly if configured); corpus checked in.

## Impact

- **Crates:** `helm-vfs` (providers, sniffer, mount lifecycle/capabilities fix); `helm-core` (workspace enter/parent); possibly `helm-testkit` fixtures; `helm-ops` unchanged for copy path.
- **Apps:** `helm-cli` product-loop evidence (workspace + ls/copy); desktop/TUI get Enter-into-archive via core with no UI redesign required.
- **Deps:** `zip`, `tar`, `flate2` (tech-stack); fuzz tooling per ARCHITECTURE.
- **Docs:** `docs/running-helm.md`, MVP-PLAN Phase 4 slice status; ADR likely for mount lifecycle / rewrite-on-commit if not covered by ADR-0012 alone.

## Decision record

This change is recorded as ADR-0028 (docs/adr/0028-archives-auto-mount-path-keyed-shared-table.md) and ADR-0029 (docs/adr/0029-trash-unsupported-fallback-to-vfs-delete.md). ADR-0025 is partially superseded by ADR-0029 for `to_os_path` Unsupported only.
