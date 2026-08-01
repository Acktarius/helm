## 1. Connection handle

- [x] 1.1 Extract SFTP connect/session into a shared connection handle with reconnect-with-backoff + re-auth; wire `SftpProvider` through it
- [x] 1.2 Classify reconnectable disconnect vs ordinary remote/Io errors; unit-test classification and backoff exhaustion
- [x] 1.3 Keep `watch: false` / `Unsupported`; ensure connect options (host key, password redaction) unchanged

## 2. Offset resume on handles

- [ ] 2.1 Track byte offset on `SftpReadSource` / `SftpWriteSink`; on reconnectable failure reconnect, reopen (staging for writes), seek, continue
- [ ] 2.2 Tests: fixture disconnect mid-read and mid-write → full content correct after resume; atomic publish still holds

## 3. Fixture disconnect API

- [ ] 3.1 Track active fixture sessions; add `disconnect_clients()` (or equivalent) without stopping accept loop
- [ ] 3.2 Integration test: connect → disconnect_clients → next op reconnects successfully

## 4. Cross-mount / product loop

- [ ] 4.1 Engine/cross-mount or provider test: kill fixture connection mid-copy → job completes with matching bytes
- [ ] 4.2 helm-cli e2e script: mid-transfer disconnect during dual-pane `file.copy`; assert markers / content; record in spine/e2e
- [ ] 4.3 Update MVP-PLAN Tier 2 + running-helm notes for reconnect; product-loop acceptance green via `forge e2e run`
