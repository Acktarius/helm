## 1. SFTP write surface

- [x] 1.1 Implement `write` (+ WriteHandle) on `SftpProvider`; set capabilities.write; unit tests vs FixtureServer
- [x] 1.2 Implement `mkdir` / `delete` (both DeleteModes) / `rename`; map errors; unit tests
- [x] 1.3 Staging + rename for atomic publish when feasible; set `atomic_publish` honestly; cover abandon/discard if claimed

## 2. Conformance + cross-mount ops

- [x] 2.1 Register SFTP in write conformance (or fixture harness covering advertised caps); skip watch / unadvertised cases
- [x] 2.2 Cross-mount Engine tests: Local→SFTP and SFTP→Local copy settle with matching bytes
- [x] 2.3 Wiring: ensure MountTable + workspace `file.copy` path uses SFTP write caps (fix any gaps)

## 3. CLI e2e + docs

- [ ] 3.1 helm-cli e2e script: fixture → connect → dual-pane → `file.copy` both directions → assert markers
- [ ] 3.2 Docs: MVP-PLAN Tier 2 transfer status; running-helm local↔SFTP copy note
- [ ] 3.3 Product-loop acceptance: green `forge e2e run`
