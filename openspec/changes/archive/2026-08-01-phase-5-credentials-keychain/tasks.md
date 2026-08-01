## 1. Credential port

- [x] 1.1 Add `helm-platform::credentials` with `CredentialStore` trait, `OsKeychain` (`keyring`), typed errors; service `helm.sftp` / account `user@host:port`
- [x] 1.2 Add `FakeCredentialStore` (in-memory); unit tests for set/get/delete/missing without OS keychain
- [x] 1.3 Wire `keyring` workspace dep; document in `docs/tech-stack.md`

## 2. Host-key TOFU

- [x] 2.1 Extend VFS host-key errors: fingerprint on untrusted; add typed `HostKeyMismatch`; map russh KeyChanged vs unknown
- [x] 2.2 Implement `accept_new_host_key` learn path (`learn_known_hosts_path`); mismatch still refuses; keep insecure fixture-only
- [x] 2.3 Tests with tempfile known_hosts: accept-new records; match allows; mismatch refuses with typed error

## 3. Connect wiring

- [x] 3.1 Extend `LocationsConnectArgs` / `SftpConnectOptions`: optional/empty password, `store_password`, `accept_new_host_key`; Debug redaction unchanged
- [x] 3.2 Resolve password (args → keychain → typed miss); store-on-success only; inject `CredentialStore` at workspace/connect boundary
- [x] 3.3 helm-cli flags/env merge for store-password + accept-new; prefer keychain when password omitted; fixtures keep CLI/env password

## 4. Docs and product loop

- [x] 4.1 Update MVP-PLAN Tier 2 + `docs/running-helm.md` for keychain + TOFU/accept-new
- [x] 4.2 E2e script and/or helm-cli tests proving accept-new and keychain preference without live Secret Service where possible; spine + `forge e2e run` green
- [x] 4.3 Product-loop acceptance: mark tasks complete; archive readiness (specs hashed via brief)
