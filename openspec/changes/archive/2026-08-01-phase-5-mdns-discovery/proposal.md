## Why

Phase 5’s “it just shows up” moment needs LAN service discovery so NAS boxes and
SFTP hosts advertised via mDNS/DNS-SD appear without manual host entry. Tier 1–3
Locations and assisted SMB already ship; discovery is the remaining browse-side
gap that feeds connect (SFTP) and OS-mount hints (SMB) without real multicast in CI.

## What Changes

- Add a portable **discovery probe** in `helm-platform` (`DiscoveryProbe`,
  `DiscoveredService`, `FakeDiscovery`, native browse via pure-Rust `mdns-sd`)
  for `_smb._tcp` and `_sftp-ssh._tcp`.
- Expose a headless **discover** product surface (core command + `helm-cli`) that
  lists discovered services as connect/mount *candidates* — not auto-registered
  Locations.
- SFTP discoveries feed `locations.connect` targets (host/port); SMB discoveries
  surface OS-mount hints and optional linkage to existing `LocationKind::Network`
  mounts (ADR-0038).
- Fixture/mock discovery for CI product loop (no LAN dependency).
- Docs + MVP-PLAN Discovery row; ADR for probe ownership + dependency choice.

**Not in this change:** auto-connect/auto-mount, in-app SmbProvider, connection
manager UI, continuous browse event stream, desktop drive-menu chrome.

## Capabilities

### New Capabilities

- `mdns-discovery`: Platform discovery probe + FakeDiscovery; browse SMB/SFTP
  DNS-SD types; CLI/core list of discovered services with fixture-backed CI loop.

### Modified Capabilities

- `locations`: Discoverable services as connect/mount candidates that can feed
  `locations.connect` (SFTP) or correlate with network Locations (SMB) — without
  inventing a new Location kind for unresolved discoveries.

## Impact

- **Crates:** `helm-platform` (new module + `mdns-sd` dep), `helm-core` (discover
  command/helpers), `helm-cli` (discover / fixture wiring), docs/ADR/MVP-PLAN.
- **Downstream:** frontends remain thin — consume discover list when UI exists;
  P2 done via `helm-cli`.
- **Deps:** pure-Rust `mdns-sd` only behind the native probe; tests use FakeDiscovery.

## Decision record

This change is recorded as ADR-0039
(`docs/adr/0039-mdns-discovery-probe.md`) — platform owns `DiscoveryProbe`;
discover candidates ≠ Locations; `mdns-sd =0.19.1`; FakeDiscovery for CI.
