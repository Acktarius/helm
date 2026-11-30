# 0151. Route Windows UNC file imports through native shares

- **Status**: Accepted
- **Date**: 2026-11-30
- **Area**: helm-vfs / helm-core
- **Related**: ADR-0096, ADR-0150

## Context

Windows file clipboard offers can name a share by UNC path even when the
workspace has no mapped drive or saved connection for it. Import jobs need
to retain that exact source through queueing and must keep native path
validation free of network calls.

## Decision

Reserve `/:unc/<server>/<share>/...` for Windows native import paths.
Resolve it through a local filesystem provider rooted at the named share.
Use the same virtual path for standard and extended UNC forms. Keep this
route in the Windows platform resolver so the queue can resolve it after a
restart without a workspace mount registration. Explicit workspace mounts
retain precedence. Validate the share and file components before routing.

## Alternatives considered

- **Register each imported share as a workspace mount** would change the
  routing revision and the undo identity on paste.
- **Require a mapped drive or existing Helm connection** would leave imports
  dependent on a separate setup step and require mapping Explorer's path to
  a drive alias.

## Consequences

### Positive

A paste queues work against the source named by Windows. Opening or
validating the import leaves the workspace route registry and undo identity
intact.

### Negative

The Windows resolver owns a second native path form and must keep the UNC
projection reversible.

### Neutral

The Windows filesystem decides share availability and access. Read errors
surface through the existing operation queue.

## References

- [OpenSpec archive](../../openspec/changes/archive/2026-11-30-windows-unc-file-interchange/)
- [File interchange specification](../../openspec/specs/file-interchange/spec.md)
