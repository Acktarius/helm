# 0040. Connection manager: TOML under data_dir; secrets stay keychain; CLI/core before UI

- **Status**: Accepted — **SMB saved kind and secret-free connect added by
  ADR-0092**
- **Date**: 2026-08-02
- **Area**: helm-core / helm-cli / Phase 5 connection-manager
- **Related**: openspec/changes/archive/2026-08-02-phase-5-connection-manager/, ADR-0034, ADR-0037,
  ADR-0039, ADR-0092, MVP-PLAN Phase 5 connection manager

## Context

Phase 5 already ships Locations, SFTP connect/transfer/reconnect, keychain
credentials (ADR-0037), assisted NAS (ADR-0038), and mDNS discovery
(ADR-0039). Daily-driver remotes still needed nicknamed persistence,
palette-searchable connect, and optional auto-reconnect on workspace open —
without a new database and without putting passwords in Helm config. Hotlist
nicknames are in-memory path labels and are the wrong model for remote connect
params.

## Decision

- **Persist saved connections as TOML** at
  `data_dir()/connections.toml` (injectable path for tests/CLI `--store` /
  workspace `--connections-store`). Ship
  `crates/helm-core/examples/connections.example.toml`. Loader fails loud on
  malformed TOML, unknown `kind`, or duplicate nicknames. Missing file → empty
  list.
- **MVP kind = `sftp` only.** Connect resolves nickname → existing SFTP
  `locations.connect` / MountTable path.
- **No secrets in the store.** Schema has no password fields; connect resolves
  credentials via OS keychain (or FakeCredentialStore in CI). Aligns with
  ADR-0037.
- **Command ids** `connections.list` / `connections.save` /
  `connections.delete` / `connections.connect` (palette-ready). Low-level
  `locations.connect` remains the param form; nickname is the saved-store
  affordance.
- **Auto-reconnect on workspace open** is best-effort for entries with
  `auto_reconnect = true`; opt out with `--no-auto-reconnect`. Distinct from
  mid-transfer reconnect (ADR-0036).
- **Ship CLI/core now; defer heavy UI chrome** (desktop/TUI connection-manager
  panels) to post-MVP.

## Alternatives considered

- **SQLite / embedded DB** — rejected: operator asked for a small structured
  file; TOML stays reviewable and hand-editable.
- **Reuse hotlist for remotes** — rejected: different semantics (path labels vs
  connect params + auto-reconnect).
- **Passwords in TOML** — rejected: violates trust boundary and ADR-0037.
- **Only CLI without registry command ids** — rejected: breaks P3 palette
  contract and frontend readiness.
- **Ship desktop chrome in the same slice** — deferred: P2 definition of done
  is headless; UI chrome is post-MVP.

## Consequences

### Positive
- Nicknamed remotes persist across sessions without retyping host/user.
- CI proves the loop with `--store` / `--fake-credentials` / fixture SFTP — no
  Secret Service or LAN required.
- Frontends can call `connections.*` when chrome lands; no second persistence
  design.

### Negative
- Users who put passwords in TOML get no schema help beyond docs and load
  rejection of unknown keys where enforced — education remains important.
- Auto-reconnect can slow or noisy-fail on workspace open (mitigated by
  best-effort + opt-out).

### Neutral
- Desktop/TUI connection-manager chrome and continuous mDNS browse remain
  follow-ups.
- In-app SMB **provider** remains out of scope (ADR-0038). Saved `kind=smb`
  (host/share, no password) and argv remount are ADR-0092.

## References

- Change: `openspec/changes/archive/2026-08-02-phase-5-connection-manager/`
- Spec: `openspec/changes/archive/2026-08-02-phase-5-connection-manager/specs/connection-manager/spec.md`
- Example: `crates/helm-core/examples/connections.example.toml`
- Product loop: `openspec/changes/archive/2026-08-02-phase-5-connection-manager/scripts/e2e-connection-manager.sh`
- Docs: `docs/running-helm.md` § Saved connections
