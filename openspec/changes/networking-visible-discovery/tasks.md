## 1. Observable discovery contract

- [x] 1.1 Test-first: make `locations.discover` replace a bounded, deduplicated workspace snapshot; add the transport-neutral `DiscoveredLocations` API query/result, exhaustive CLI/desktop consumers, generated types, and schema snapshots; verify with scoped API/core/CLI tests.

## 2. Cached network availability

- [x] 2.1 Test-first: preserve deterministically inaccessible network mounts and typed errors in `DriveSnapshot`, map cached reachable/unavailable/inconclusive facts through the pure core availability projection, and verify platform/core/CLI behavior without timing assertions.

## 3. Remote pane identity

- [ ] 3.1 Test-first: retain saved nicknames on mounted SFTP Locations, refine pane chrome from the longest remote mount, add Network/Sftp provider-chip accents, and verify direct/saved/nested identities plus shipped-theme presentation.

## 4. Desktop discovered-location flow

- [ ] 4.1 Test-first: load mounted/saved rows before discovery, render the last Discovered section with bounded partial-error state and expanded filtering, route SFTP to a prefilled unsaved connection form, correlated SMB to `locations.open`, and unmounted SMB to an honest inert row; verify controller/orchestration/accessibility behavior.

## 5. Product loop and documentation

- [ ] 5.1 Extend the existing desktop locations-menu acceptance rig with deterministic discovery and unavailable-drive fixtures; prove command → cache → query → actionable UI plus remote label/availability outcomes through a green `forge e2e run`, then update networking/user/operator docs and record test evidence.
