## 1. Platform discovery probe

- [x] 1.1 Add `helm-platform` discovery module: `DiscoveredService`,
      `DiscoverySnapshot`, `DiscoveryProbe` trait, typed errors
- [x] 1.2 Implement `FakeDiscovery` (in-memory / JSON-loadable) with unit tests
- [x] 1.3 Add `mdns-sd` dependency and `MdnsDiscoveryProbe` browsing
      `_smb._tcp.local.` + `_sftp-ssh._tcp.local.` with timeout + partial errors
- [x] 1.4 Export module from `helm-platform` lib; document alongside drives/trash

## 2. Core discover surface

- [ ] 2.1 Add `locations.discover` (or `discover.list`) command args + catalog
      entry returning discovered services as JSON-serializable results
- [ ] 2.2 Wire Workspace inject/browse of `DiscoveryProbe`; SFTP → connect-target
      fields; SMB → OS-mount hint + optional network Location id match
- [ ] 2.3 Unit tests with FakeDiscovery (no network)

## 3. helm-cli product loop

- [ ] 3.1 Add `helm-cli discover` (and/or workspace query) with
      `--discovery-fixture` JSON
- [ ] 3.2 Integration test: fixture SMB+SFTP appear; locations.list unchanged
- [ ] 3.3 Add `scripts/e2e-mdns-discovery.sh` + wire `e2e.json` / spine evidence

## 4. Docs, ADR, MVP-PLAN

- [ ] 4.1 Document discover + fixture path in `docs/running-helm.md`; update
      `docs/MVP-PLAN.md` Discovery row; note `mdns-sd` in tech-stack if required
- [ ] 4.2 Draft ADR (platform DiscoveryProbe + mdns-sd; candidates ≠ Locations)
- [ ] 4.3 Product-loop acceptance: green `forge e2e run` for this change
