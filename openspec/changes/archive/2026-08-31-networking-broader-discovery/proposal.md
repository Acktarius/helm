## Why

Helm's live Locations menu still sees only SMB and SFTP advertisements over
DNS-SD, so AFP, NFS, WebDAV, FTP, and Windows Publication Services computers are
invisible. Slice 4 supplied the bounded live cache; Slice 5 can now widen its
inputs without changing discovery ownership or mounting policy.

## What Changes

- Browse AFP, NFS, WebDAV, secure WebDAV, FTP, and device-info DNS-SD records in
  addition to the existing SMB and SFTP types.
- Add a bounded WS-Discovery probe for Microsoft `pub:Computer` responses and
  merge it with DNS-SD behind the existing `DiscoveryProbe` boundary.
- Preserve successes when either a service type or a whole protocol backend
  fails, while keeping merged snapshots bounded and deterministic.
- Add advisory OS-mount and external-client candidate kinds. Unsupported
  protocols remain informational and perform no automatic action.
- Use matching `_device-info` records to improve human labels without showing
  device-info as standalone candidates.
- Extend the deterministic desktop networking loop to prove broader discovery,
  merge behavior, enrichment, partial failures, and unchanged SFTP prefill.

## Capabilities

### New Capabilities

- `ws-discovery`: bounded, socket-contained discovery of Microsoft Publication
  Services computers from validated WS-Discovery ProbeMatch responses.

### Modified Capabilities

- `mdns-discovery`: browse the additional DNS-SD families and compose protocol
  snapshots without losing partial successes.
- `frontend-api`: expose additive advisory discovery kinds while keeping
  candidates non-secret and non-registering.
- `desktop-overlays`: render enriched OS-mount and external-client advisory rows
  as inert, searchable candidates.
- `shell-acceptance`: prove the merged protocol path through the existing live
  desktop Locations menu.

## Impact

This changes `helm-platform` discovery I/O and fixtures, `helm-core` candidate
normalization, the `helm-api` schema and generated TypeScript, desktop Locations
rows, CLI/default desktop probe construction, acceptance fixtures, focused docs,
and ADR references. It may add a small XML parser dependency already present in
the workspace lockfile. It adds no provider, credential flow, persisted-data
change, automatic mount, metadata HTTP fetch, or new settings surface.

## Decision record

This change is recorded as ADR-0089
(`docs/adr/0089-composite-lan-discovery-bounds-publication-services.md`).
