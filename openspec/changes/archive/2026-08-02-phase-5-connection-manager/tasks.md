## 1. Connection store (core)

- [x] 1.1 Add typed `SavedConnection` model + TOML load/save module in
      `helm-core` (injectable path; default `data_dir()/connections.toml`)
- [x] 1.2 Enforce unique nickname upsert, sftp-only kind, no password fields;
      typed errors for missing file vs malformed vs not-found
- [x] 1.3 Unit tests for round-trip, upsert, delete, unknown kind, empty missing
      file; ship `connections.example.toml`

## 2. Commands + workspace wiring

- [x] 2.1 Add `connections.list|save|delete|connect` args, catalog entries, and
      handlers; connect resolves nickname → existing SFTP connect path
- [x] 2.2 Wire injectable connection store on `Workspace`; implement
      auto-reconnect-on-open (best-effort) with opt-out
- [x] 2.3 Unit/integration tests with FakeCredentialStore + temp TOML (no
      network)

## 3. helm-cli product loop

- [x] 3.1 Add `helm-cli connections` subcommands (list/save/delete/connect) and
      workspace auto-reconnect flag wiring
- [x] 3.2 Add `scripts/e2e-connection-manager.sh` (fixture SFTP: save→list→
      connect-by-nickname→locations→delete; auto-reconnect open)
- [x] 3.3 Wire `spine.json` + `e2e.json`; product-loop acceptance green
      `forge e2e run`

## 4. Docs, ADR, MVP-PLAN

- [x] 4.1 Document connections TOML + CLI in `docs/running-helm.md`; update
      `docs/MVP-PLAN.md` Phase 5 connection-manager + exit notes
- [x] 4.2 Draft ADR (TOML under data_dir; secrets stay keychain; CLI/core vs UI)
- [x] 4.3 Confirm e2e green and mark tasks complete for verify/review/finish
