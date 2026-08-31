## 1. Decision and shared contract

- [x] 1.1 Write and accept the ADR for a composite LAN discovery probe, truthful advisory kinds, `pub:Computer` filtering, and no metadata fetch; update the ADR index and tech-stack dependency record before production code.
- [x] 1.2 Test-first: add additive `os_mount` and `external` discovery kinds to core/API, regenerate the schema snapshot and TypeScript types, and update every exhaustive Rust frontend consumer.

## 2. Platform discovery backends

- [ ] 2.1 Test-first: make mDNS browse all eight supported DNS-SD types under one deadline, preserving per-type partial failures and fixed/socket-free fixture behavior.
- [ ] 2.2 Test-first: add bounded WS-Discovery Probe XML construction and parsing that accepts only related Microsoft `pub:Computer` ProbeMatches and safely derives a host without fetching metadata.
- [ ] 2.3 Test-first: add the IPv4 SOAP-over-UDP WS-Discovery transport with deadline, datagram/match caps, TTL 1, typed partial errors, and deterministic no-multicast test seams.
- [ ] 2.4 Test-first: add the concurrent composite/LAN probe with deterministic merge/dedupe and change production default construction without extending one browse timeout.

## 3. Product mapping and consumers

- [ ] 3.1 Test-first: normalize the broader service families in core, enrich same-host candidates from device-info, drop standalone device-info, and preserve the existing 128-candidate/error caps and SMB/SFTP actions.
- [ ] 3.2 Test-first: render OS-mount and external-client advisory rows in the desktop as searchable, accessible, inert actions while keeping SFTP prefill and correlated SMB open behavior unchanged.
- [ ] 3.3 Update CLI, desktop, TUI, module/user/operator docs, and the networking plan to describe the composite one-shot/continuous split, protocol bounds, IPv4/local-subnet limit, and unsupported-provider honesty.

## 4. Product-loop acceptance

- [ ] 4.1 Extend the deterministic desktop networking autorun to use the real composite with child fakes and prove late extra DNS-SD plus WSD rows, device-info enrichment, independent partial failure, inert advisory actions, and the unchanged real SFTP prefill path; make `forge e2e run` green.
