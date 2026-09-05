# 0095. OS-assisted SMB lifecycle uses exact share identity

- **Status**: Accepted
- **Date**: 2026-09-05
- **Area**: locations / platform / core / frontends
- **Related**: openspec/changes/archive/2026-09-05-network-share-controls/,
  ADR-0038, ADR-0040, ADR-0085, ADR-0092

## Context

Helm delegates SMB mounts and credentials to the operating system, but its
location model did not preserve the mounted share's authoritative host/share
identity. Display-label and hostname fallback could select a sibling share,
and mounting one share hid the server entry needed to reach its other shares.
The product also had no safe selected-share disconnect path.

## Decision

Keep the assisted-mount boundary from ADR-0038 and model an SMB server, share,
OS mount, and saved shortcut as separate identities and lifetimes. Preserve an
optional normalized SMB host/share identity from platform mount metadata
through core and the public API. Open, status, reconnect, and disconnect MUST
match the complete authoritative pair; labels, paths, hostname-only matches,
and substrings do not establish identity.

Use an injectable platform SMB service for bounded server browsing and normal
selected-mount disconnect. The OS continues to own SMB authentication and
mount policy. Core commands own cached browse state, stale-request rejection,
busy-operation checks, drive refresh, exact removal verification, and cleanup
of affected pane/view state. A disconnect keeps sibling mounts and saved
shortcuts and never forces an unmount.

Expose platform capability limits as typed outcomes. Linux uses GIO/GVfs,
with GTK mount operations in the desktop authentication path. Windows uses
native share enumeration and disconnects mapped drives without force. macOS
supports normal selected-mount disconnect, while share enumeration remains
unsupported until an OS source can provide exact machine-readable identity.
Known shares and manual entry remain available when enumeration is unavailable.

## Alternatives considered

- **Infer a share from labels, mount paths, or hostname matches** — rejected
  because a server can expose multiple shares and display text is not identity.
- **Add an in-process SMB provider** — rejected for this change; it would move
  credentials, protocol behavior, and mount policy into Helm contrary to
  ADR-0038.
- **Use force or privileged unmount commands** — rejected because disconnect
  must preserve other applications' work and report busy or permission errors.
- **Parse macOS `smbutil` display columns** — rejected because its human text
  cannot prove exact share boundaries for every valid name.

## Consequences

### Positive

- Multiple shares on one server remain independently visible and controllable.
- Open and disconnect cannot silently target a sibling share.
- The same command/query behavior is available to headless and graphical
  frontends, with deterministic fake-service coverage.

### Negative

- Platform adapters and mount metadata carry more typed state.
- Native capabilities differ: macOS has no automatic share enumeration, and
  Windows disconnect is limited to mapped drives.

### Neutral

- SMB credentials remain outside Helm and existing saved connection files need
  no migration.
- Location ids remain root-derived; the exact endpoint is additional metadata.
- NFS, AFP, WebDAV, and an in-process SMB protocol provider remain out of scope.

## References

- Archive: `openspec/changes/archive/2026-09-05-network-share-controls/`
- Specs: `openspec/specs/network-share-controls/spec.md`,
  `openspec/specs/locations/spec.md`,
  `openspec/specs/assisted-network-mount/spec.md`
- Prior decisions: ADR-0038, ADR-0040, ADR-0085, ADR-0092
