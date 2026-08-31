# 0038. MVP NAS browsing via assisted OS mounts (no in-app SMB)

- **Status**: Accepted — **OS-opener assistance boundary refined by ADR-0090**
- **Date**: 2026-08-01
- **Area**: locations / platform-drives / Phase 5 Tier 3
- **Related**: openspec/changes/phase-5-smb-spike/, ADR-0032, ADR-0033,
  ADR-0034, ADR-0090, `spikes/smb-viability/NOTES.md`, MVP-PLAN R1

## Context

MVP-PLAN R1 required a timeboxed decision among pure-Rust SMB2/3, GPL-linked
`libsmbclient`, and assisted OS mounting. Phase 5 Tier 1 already enumerates
OS network mounts as `LocationKind::Network` and opens them through
LocalProvider (with listing deadlines). Shipping an in-app SMB client needs a
dependency that is clearly viable for a shipping file manager.

## Decision

- **MVP Tier 3 NAS browsing = assisted OS mount**: the user mounts SMB/NFS
  (or platform equivalents) with the OS; Helm lists those volumes as network
  Locations and opens them via the existing local VFS path.
- **Do not** link `libsmbclient` / GPL SMB bindings into the default Helm
  build.
- **Do not** ship an in-app `SmbProvider` in this MVP slice. Revisit under a
  separate change when a pure-Rust client is clearly production-ready
  (stable minors + proven browse/read against Samba and a consumer NAS).
- Document mount recipes and operator verify
  (`helm-cli drives --kind network [--require-network]`) so the product loop
  for “browse a NAS” is explicit.

## Alternatives considered

- **Pure-Rust `smb2` / `smb` as SmbProvider** — rejected for MVP: `smb2` is
  barely past 90 days with 0.x churn; `smb` is older but still 0.x with known
  sequential-I/O limits. Not clearly viable for the default binary.
- **`pavao` / libsmbclient** — rejected: native dep and GPL contamination risk
  for distribution of the default build.
- **Helm shells out to mount** — rejected for this slice: OS mount UX already
  exists; Helm should consume mounts, not own mount privilege/policy.

## Consequences

### Positive
- NAS browse works wherever the OS can mount the share — same panes, listing
  budgets, and LocalProvider semantics as other network mounts.
- No GPL in the default build; no fragile 0.x SMB client as a product dep.
- Spike notes record revisit criteria.

### Negative
- Users must mount outside Helm (no in-app “connect to `\\nas\share`” yet).
- Auth/reconnect for SMB stays an OS concern (unlike SFTP’s in-app keychain).

### Neutral
- mDNS discovery and connection-manager UI remain separate Phase 5 follow-ups.
- In-app SMB may return post-MVP or mid–Phase 5 if crates mature.

## References

- Spike: `spikes/smb-viability/NOTES.md`
- Archive: `openspec/changes/archive/2026-08-01-phase-5-smb-spike/`
- Specs: `assisted-network-mount`, `locations`, `platform-drives`
