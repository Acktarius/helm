# 0075. Unix drive capacity uses libc statvfs at the platform boundary

- **Status**: Accepted
- **Date**: 2026-08-15
- **Related**: ADR-0032 (Locations registry from OS drives), openspec/changes/archive/2026-08-15-add-drive-space-usage/, docs/tech-stack.md

## Context

Helm already enumerates OS drives once behind `helm-platform::DriveCache`, but
the Unix path had no capacity query. Capacity needs one native call per
enumerated mount, with the caller-available value rather than root-reserved
space. Pulling in a system-monitoring library would add a second enumeration
and refresh model, while hand-writing the platform `statvfs` structure would
duplicate ABI layout that the Rust ecosystem already maintains.

## Decision

Use the target-gated `libc` 0.2 crate in `helm-platform` to call `statvfs`
during the cached Unix drive probe. Compute total bytes from
`f_blocks * f_frsize` and available bytes from `f_bavail * f_frsize`, with
overflow-safe arithmetic. Treat capacity as optional decoration: a failed
call records a typed per-drive error and leaves that drive usable with unknown
capacity. Keep Windows on the existing local FFI pattern with
`GetDiskFreeSpaceExW`; do not add polling or a second drive inventory.

## Alternatives considered

- **`sysinfo`** — rejected because its monitoring-oriented refresh and drive
  inventory duplicate Helm's existing one-shot cached probe.
- **Run and parse `df`** — rejected because process spawning, locale-sensitive
  output, and platform command availability are weaker than a direct OS call.
- **Hand-write the Unix ABI declarations** — rejected because `statvfs` layout
  varies by target and `libc` already owns that compatibility boundary.

## Consequences

- `helm-platform` has one small, target-gated direct dependency for the Unix
  filesystem ABI.
- Drive enumeration remains the single source of identity, classification,
  availability, and capacity; no background refresh loop is introduced.
- Callers receive raw optional byte counts and keep presentation policy in the
  CLI, desktop, and TUI.
- Capacity can be stale for the lifetime of the drive-cache snapshot, matching
  the existing enumeration cache contract.

## References

- Archive: openspec/changes/archive/2026-08-15-add-drive-space-usage/
