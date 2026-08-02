## Context

Helm Phase 5 already has Locations (OS mounts + SFTP remotes), assisted NAS via
OS mount (ADR-0038), and keychain-backed SFTP connect. MVP-PLAN still lists
mDNS/DNS-SD discovery (`_smb._tcp`, `_sftp-ssh._tcp`) as the automatic “drive
menu” moment. Platform already owns OS seams behind traits (`DriveProbe`,
`Trash`, `CredentialStore`) with fakes for CI — discovery must follow that
pattern.

## Goals / Non-Goals

**Goals:**

- Portable `DiscoveryProbe` in `helm-platform` with FakeDiscovery for tests/CI.
- Native one-shot browse of `_smb._tcp.local.` and `_sftp-ssh._tcp.local.` via
  `mdns-sd`, with timeout and partial-failure degradation.
- Core + `helm-cli` surface to list discoveries; SFTP → connect target shape;
  SMB → OS-mount hint / match network Location if present.
- Green fixture-backed product loop (`forge e2e run`).

**Non-Goals:**

- Auto-register Locations or auto-connect/mount on discovery.
- In-app SMB provider or GPL `libsmbclient`.
- Desktop UI / continuous browse stream / advertising Helm via mDNS.
- Credential guessing from discovery TXT records.

## Decisions

### 1. Separate discover list (not `LocationKind::Discovered`)

**Chosen:** `locations.discover` / CLI `discover` returns candidates. Locations
remain browsable roots only (OS mounts + connected remotes).

**Rejected:** Merging unresolved services into `locations.list` — would break
“open navigates a pane” and muddy ADR-0038’s network-mount meaning.

### 2. Platform owns the probe; `mdns-sd` for native

**Chosen:** Trait + FakeDiscovery + `MdnsDiscoveryProbe` wrapping `mdns-sd`
(pure Rust, sync-friendly, no async runtime). All OS/network socket use stays in
`helm-platform`.

**Rejected:** Shelling out to `avahi-browse` / `dns-sd` (non-portable, hard to
fake); pulling an async-only stack into platform for a one-shot browse.

### 3. One-shot browse with timeout

**Chosen:** `browse(timeout) -> DiscoverySnapshot { services, errors }`. Explicit
refresh each call (or CLI invoke). Partial errors per service type.

**Rejected:** Long-lived daemon + event subscription in core for MVP — overkill
for P2 CLI; can revisit for desktop drive menu.

### 4. Product mapping

| Type | Action |
| --- | --- |
| `_sftp-ssh._tcp` | Host/port (and instance name) as connect target for `locations.connect` |
| `_smb._tcp` | Hint to mount via OS; if a network Location label/host correlates, report the Location id |

### 5. CI fixture

**Chosen:** JSON discovery fixture → `FakeDiscovery` injected into workspace /
`helm-cli discover --fixture`. Never open multicast sockets in CI.

## Risks / Trade-offs

| Risk | Mitigation |
| --- | --- |
| `mdns-sd` beta / RFC gaps | Probe behind trait; FakeDiscovery is CI path; native failures degrade typed |
| Multicast blocked in containers | Expected — empty + error; docs note LAN-only for live browse |
| SMB instance names ≠ mount paths | Hint-only; matching is best-effort, never invents mounts |
| TXT may contain sensitive hints | Do not store TXT as secrets; display non-secret keys only if needed |

## Migration Plan

Additive only. No breaking Location API. Archive + ADR-0039 (probe ownership /
mdns-sd). Rollback = unused module + CLI subcommand removal.

## Open Questions

None blocking — operator waived interactive gates with design recommendations locked.
