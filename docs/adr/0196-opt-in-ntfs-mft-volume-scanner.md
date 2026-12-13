# 0196. Opt-in elevated NTFS MFT/USN fast volume scanner

- **Status**: Accepted
- **Date**: 2026-12-13
- **Area**: Space usage / Windows NTFS performance
- **Related**: ADR-0047, ADR-0166, [performance-phase-4](../../openspec/changes/archive/2026-12-13-performance-phase-4/proposal.md)

## Context

Helm's parallel `BulkDirReader` walker already scans 10,000 folders in ~640 ms (11.5× faster than baseline), which is near the Windows filesystem API ceiling for unprivileged users. However, tools like WizTree and Everything scan entire NTFS volumes (millions of files) in under a second by reading the NTFS Master File Table / USN metadata directly via `DeviceIoControl(FSCTL_ENUM_USN_DATA)`.

Reading raw volume USN/MFT records on Windows requires administrator elevation (opening `\\.\X:`), and only applies to local NTFS volumes. Enabling it unconditionally or prompting for UAC unexpectedly would violate Helm's predictability and least-privilege principles.

## Decision

Introduce an **opt-in** machine-local feature toggle `HELM_NTFS_MFT_SCAN=1` (default off, documented in `.env.example`):

1. **Explicit opt-in:** Disabled by default; enabled via `HELM_NTFS_MFT_SCAN=1` on Windows NTFS hosts running elevated without altering `helm-api` wire schemas.
2. **Graceful transparent fallback:** When enabled on Windows, `helm_platform::ntfs_mft::enumerate_volume_if_opted_in` attempts an in-process `FSCTL_GET_NTFS_VOLUME_DATA` + `FSCTL_ENUM_USN_DATA` scan for local NTFS targets. If the process is not elevated (`ERROR_ACCESS_DENIED`), the volume is not NTFS, or any I/O error occurs, Helm falls back silently and transparently to the parallel `BulkDirReader` directory walker without ever spawning an unexpected UAC prompt.
3. **No background daemon or persistent index:** Follows ADR-0166 — the fast scan builds a transient in-memory directory map for the requested scan and drops it on completion.

## Alternatives considered

- **Always-on privileged Windows service:** Adds installer complexity, persistent background RAM/CPU footprint, and elevated attack surface; deferred unless users demand non-admin MFT scans.
- **Triggering UAC automatically on space-usage:** Disrupts keyboard-first flow and violates least privilege.

## Consequences

### Positive

- Elevated sessions on Windows NTFS get near-instant volume-wide directory enumeration via `FSCTL_ENUM_USN_DATA`.
- Non-elevated users and non-NTFS/Unix volumes see zero behavior change and zero failures.

### Negative

- `FSCTL_ENUM_USN_DATA` enumerates file references and parent links (names and tree structure) without logical file sizes unless paired with MFT record reads; size aggregation uses exact NTFS metadata where available and falls back cleanly to the parallel walker when file sizes are required without full MFT `$DATA` parsing.

### Neutral

- Keeps `settings.toml` backward-compatible via `#[serde(default)]`.

## References

- [performance-plan.md](../performance-plan.md)
- [agent-settings-guide.md](../agent-settings-guide.md)
- [Archived change](../../openspec/changes/archive/2026-12-13-performance-phase-4/proposal.md)
