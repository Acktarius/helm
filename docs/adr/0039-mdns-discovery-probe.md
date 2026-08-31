# 0039. mDNS discovery probe in platform; candidates are not Locations

- **Status**: Accepted — **continuous-browse deferral superseded by ADR-0086;
  protocol set and production default extended by ADR-0089**
- **Date**: 2026-08-01
- **Area**: helm-platform / helm-core / Phase 5 discovery
- **Related**: openspec/changes/phase-5-mdns-discovery/, ADR-0032, ADR-0038,
  ADR-0089, MVP-PLAN Phase 5 Discovery

## Context

Phase 5 needs LAN service discovery so NAS boxes and SFTP hosts advertised via
mDNS/DNS-SD appear without manual host entry. Tier 1–3 Locations and assisted
SMB (ADR-0038) already ship; discovery is the browse-side gap that feeds
`locations.connect` (SFTP) and OS-mount hints (SMB). CI must prove the product
loop without live multicast.

## Decision

- **`helm-platform` owns the discovery probe** behind a portable
  `DiscoveryProbe` trait returning `DiscoverySnapshot` / `DiscoveredService`.
  Multicast and `#[cfg(target_os)]` branching stay in platform only.
- **Native browse uses pure-Rust `mdns-sd` pinned at `=0.19.1`** via
  `MdnsDiscoveryProbe`, one-shot browse of `_smb._tcp.local.` and
  `_sftp-ssh._tcp.local.` with timeout and partial per-type error reporting.
- **`FakeDiscovery`** (in-memory / JSON-loadable) is the CI and test path; it
  never opens network sockets.
- **Discover results are candidates, not Locations.** `helm-cli discover` and
  core `locations.discover` list connect/mount hints only — they do **not**
  register entries in the Location registry. SFTP discoveries supply host/port
  for `locations.connect`; SMB discoveries supply OS-mount hints and may
  correlate with an existing `LocationKind::Network` id when host/port match a
  mounted share.
- Headless product loop via `helm-cli discover --discovery-fixture` (P2).

## Alternatives considered

- **Discovery in `helm-core` with direct socket code** — rejected: violates
  platform boundary; multicast belongs beside drives/trash in `helm-platform`.
- **Auto-register discoveries as Locations** — rejected: unresolved LAN
  advertisements are not browsable roots; SFTP still needs credentials and
  connect; SMB still needs an OS mount (ADR-0038).
- **Continuous browse / event stream** — deferred for this slice; ADR-0086 later
  assigns continuous desktop discovery to a workspace-owned worker.
- **Bonjour / Avahi bindings** — rejected for MVP: pure-Rust `mdns-sd` keeps
  the default build free of native deps; trait + FakeDiscovery contain beta risk.

## Consequences

### Positive
- LAN SMB/SFTP advertisements surface headlessly via `helm-cli discover`.
- CI and product loops run with fixture JSON — no LAN dependency.
- Frontends stay thin: consume discover output when drive-menu UI exists.
- Partial browse failures degrade typed without dropping successful types.

### Negative
- Native browse quality depends on `mdns-sd` maturity; failures are typed, not
  silent.
- No in-app “connect from discovery” wizard yet — user/script maps candidates
  to `locations.connect` or OS mount recipes.

### Neutral
- Connection-manager UI remains a Phase 5 follow-up. ADR-0086 supersedes the
  continuous-browse deferral while preserving one-shot CLI discovery.
- In-app SmbProvider unchanged (ADR-0038).

## References

- Change: `openspec/changes/phase-5-mdns-discovery/`
- Spec: `openspec/specs/mdns-discovery/spec.md` (via change delta)
- Product loop: `openspec/changes/archive/2026-08-01-phase-5-mdns-discovery/scripts/e2e-mdns-discovery.sh`
- Platform module: `crates/helm-platform/src/discovery.rs`
