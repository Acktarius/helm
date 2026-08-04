# 0032. Locations registry from OS drives; VolumeKind includes Network

- **Status**: Accepted
- **Date**: 2026-08-01
- **Area**: helm-platform / helm-core
- **Related**: openspec/changes/archive/2026-08-01-phase-5-locations-os-network/, openspec/specs/locations/spec.md, openspec/specs/platform-drives/spec.md, MVP-PLAN Phase 5 Tier 1

## Context

Phase 5 needs “everything is a Location,” but drive enumeration was Unix
root-only, `VolumeKind` lacked Network, and Alt+F1 had no headless list/open
path. SFTP/SMB clients come later; OS-mounted network volumes must show up now.

## Decision

- Expand platform probes (Linux `/proc/mounts`, macOS mounts, Windows letters +
  mapped/UNC) with `VolumeKind::{System, Local, Network}`; only **listable**
  roots become Ok entries (`metadata` + `read_dir`).
- Core owns a `Location` registry (stable id from normalized root) mapped from
  DriveCache; product commands are `locations.list` / `locations.open`.
- All OS roots still use LocalProvider; no remote VFS provider in this slice.
- SFTP / in-app SMB / mDNS / keychain remain deferred. Listing deadlines:
  ADR-0033.

## Alternatives considered

- **Extend DriveEntry only** — rejected: no stable product id/command surface for remotes later.
- **Frontend-only drive menu** — rejected: breaks P2 / helm-cli.
- **Include listing budgets now** — deferred to a follow-up Phase 5 slice.

## Consequences

### Positive
- Mounted NAS volumes can be listed and opened via CLI/commands.
- Remotes later plug into the same Location shape.

### Negative
- Hung `metadata`/`stat` on navigate can still block (listing `list` hang is
  covered by ADR-0033).
- `panel.drive_menu` is a UI entry-point no-op (ADR-0051); the desktop opens
  the locations overlay and navigates via `Query::Locations` / `locations.open`.

### Neutral
- Multi-mount Unix MountTable roots map per-entry (no longer collapse onto `/`).

## References

- Archive: `openspec/changes/archive/2026-08-01-phase-5-locations-os-network/`
- Specs: `openspec/specs/locations/spec.md`, `openspec/specs/platform-drives/spec.md`
