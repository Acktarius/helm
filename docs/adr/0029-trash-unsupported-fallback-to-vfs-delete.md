# 0029. Trash falls back to VFS delete when to_os_path is Unsupported

- **Status**: Accepted
- **Date**: 2026-08-01
- **Area**: helm-ops / os-trash
- **Related**: ADR-0025 (partially superseded for Unsupported only), openspec/changes/archive/2026-08-01-phase-4-archives-as-directories/, openspec/specs/os-trash/spec.md, openspec/specs/archive-provider/spec.md

## Context

ADR-0025 required trash jobs never call `VfsProvider::delete`, and to fail closed
when the platform refuses — so F8 never silently becomes permanent delete on an
OS-backed path. Archive providers (and FakeVfs) report `to_os_path` as
**Unsupported**: there is no OS trash for a zip member. Strict ADR-0025 left F8
inside an archive as a hard failure with no recoverable or permanent outcome.

## Decision

- When `to_os_path` returns **`VfsError::Unsupported`**, `execute_trash` MAY
  invoke `VfsProvider::delete` (member delete / provider-permanent removal) so
  F8 inside an archive removes the member. This is **not** OS-recoverable trash;
  it is the only honest completion for non-OS paths.
- When `to_os_path` **succeeds** and the platform trash port then refuses,
  behavior remains ADR-0025: fail the item, **do not** fall through to
  `VfsProvider::delete` (no silent permanent delete of a real OS file).
- ADR-0025’s “never VFS delete” rule is **narrowed**: it applies after a
  successful OS-path resolve, not when OS trash is definitionally unavailable.

## Alternatives considered

- **Keep hard fail on Unsupported** — rejected: F8 in archive is a dead key.
- **Bind F8 to permanent delete only inside archives** — rejected: two meanings
  for one chord; harder to explain than one fallback at the Unsupported seam.
- **Fake OS trash for archive members** — rejected: not recoverable in the OS UI.

## Consequences

### Positive
- F8 works inside zip/tar; product matches “archives as directories” for delete.
- OS-path refuse path stays fail-closed (no silent permanent delete).

### Negative
- Users may expect Recycle Bin recoverability for archive members — they do not
  get it; messaging should stay honest (member gone).
- Live os-trash wording must stay aligned with this narrowing (see References).

### Neutral
- FakeVfs trash in tests also takes the Unsupported→delete path.

## References

- Archive: `openspec/changes/archive/2026-08-01-phase-4-archives-as-directories/`
- Specs: `openspec/specs/os-trash/spec.md`, `openspec/specs/archive-provider/spec.md`
- Code: `crates/helm-ops/src/runner.rs` (`execute_trash`)
- Prior: `docs/adr/0025-recoverable-delete-is-os-trash-via-platform.md`
