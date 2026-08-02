## Context

Phase 5 Tier 1–3 + discover + keychain + session reconnect are shipped.
MVP-PLAN still lists “Connection manager UI: saved locations with nickname,
auto-reconnect, palette-searchable”. User scope for this slice: **CLI/core
complete**, no heavy desktop chrome; small structured TOML, not a new DB.
Credentials stay in OS keychain (ADR-0037). Hotlist nicknames are in-memory
path labels — wrong model for remote connect params.

## Goals / Non-Goals

**Goals:**

- Typed saved-connection model + load/save TOML under
  `data_dir()/connections.toml` (injectable path for tests).
- Commands + `helm-cli connections` for list/save/delete/connect-by-nickname.
- Connect resolves nickname → `Workspace::connect_sftp_with` (password from
  keychain / FakeCredentialStore).
- On workspace open, best-effort auto-connect for `auto_reconnect = true`.
- Green fixture-backed e2e; docs + MVP-PLAN Phase 5 exit notes; ADR.

**Non-Goals:**

- Desktop/TUI connection-manager chrome.
- SMB as an in-app saved kind (Network Locations / assisted mount remain).
- Passwords or private keys in TOML.
- Changing mid-transfer reconnect (ADR-0036) semantics.
- Connection pooling / shared remote-connection layer.

## Decisions

### 1. TOML file under data_dir (not DB, not hotlist)

**Chosen:** `[[connection]]` array in `<data_dir>/connections.toml`. Ship
`connections.example.toml`. Loader fails loud on malformed TOML / unknown kind
/ duplicate nicknames.

**Rejected:** SQLite (user asked for small structured file); persisting via
hotlist (different semantics).

### 2. MVP kind = `sftp` only

**Chosen:** `kind = "sftp"` required; unknown kinds are load errors. Connect
always goes through existing SFTP location mount.

**Rejected:** Generic URI blob without kind — harder to validate and to map to
providers.

### 3. Command ids under `connections.*`

**Chosen:** New catalog entries `connections.list|save|delete|connect` rather
than overloading `locations.connect` with optional nickname. Keeps
`locations.connect` as the low-level param form; nickname is the saved-store
affordance. Palette titles include “Connect saved location”.

**Rejected:** Only CLI without registry ids — breaks P3 palette contract and
frontend readiness.

### 4. Auto-reconnect orchestration on open

**Chosen:** When a connections path is configured (default data_dir file if
present), workspace open iterates `auto_reconnect` entries and attempts
connect; failures are collected/reported, workspace still usable.
`--no-auto-reconnect` / missing file = skip. Does **not** mean mid-session
transparent reconnect (already ADR-0036).

### 5. Secret boundary

**Chosen:** Store never accepts or serializes password fields. Connect uses
existing keychain resolve. Document explicitly in ADR + running-helm.

## Risks / Trade-offs

| Risk | Mitigation |
| --- | --- |
| Auto-reconnect slows/fails workspace open | Best-effort + timeout via existing connect deadlines; CLI opt-out |
| Nickname collision / case surprises | Unique nickname, fail on duplicate save; document case-sensitive |
| Users put passwords in TOML | Schema has no password field; docs + ADR; reject unknown keys if practical |
| Desktop UI still missing | Explicit MVP-PLAN note: CLI/core shipped; chrome post-MVP |

## Migration Plan

Additive. Empty/missing file = no saved connections. Rollback = unused module +
CLI subcommand. Archive + ADR for store path + secret boundary.

## Open Questions

None blocking — operator waived interactive gates; design locked to Approach A.
