# Networking plan — discovery, connections, and remote-pane UX

- **Status**: Slices 1–3 shipped; later slices remain proposals
- **Date**: 2026-08-30
- **Area**: `helm-platform` discovery/drives · `helm-core` locations/connections ·
  `helm-desktop` drive menu + pane chrome
- **Related**: ADR-0032, ADR-0034, ADR-0036, ADR-0037, ADR-0038, ADR-0039,
  ADR-0040, ADR-0056, ADR-0076 · [roadmap.md](roadmap.md) R12 ·
  [user-guide.md](user-guide.md) § Connections and network locations

This document records where Helm's networking stands today and the proposed later
slices. Slices 1–3 now ship: visible one-shot discovery, truthful remote pane identity,
and cached network availability. Items that change a recorded decision remain proposals
and need an ADR before code.

---

## 1. Where networking stands today

SFTP is a real in-app provider. SMB/NFS remains an OS mount concern. The desktop
Locations menu now joins those paths with one-shot discovery without changing who owns
the mount.

### 1.1 SFTP — full in-app provider

| Piece | Location |
| ----- | -------- |
| Provider | `crates/helm-vfs/src/sftp.rs` (~1150 lines) |
| Connect options / reconnect | `crates/helm-vfs/src/sftp_conn.rs`, ADR-0036 (transparent reconnect + offset resume) |
| Credentials | OS keychain via `crates/helm-platform/src/credentials.rs`, host-key TOFU — ADR-0037 |
| Saved hosts | `crates/helm-core/src/connections.rs` → `<data_dir>/connections.toml`, ADR-0040 |
| Mount / unmount | `Workspace::connect_sftp` / `disconnect_location` in `crates/helm-core/src/workspace/locations.rs` |
| Desktop UI | `apps/helm-desktop/frontend/src/overlays/ConnectionsOverlay.tsx` + `connections.ts` |
| Test fixture | `crates/helm-vfs/src/sftp_fixture.rs`, autorun harness `apps/helm-desktop/src/connections_autorun.rs` |

A connected SFTP host becomes a `LocationKind::Remote` on the mount table and
browses through the normal pane, listing, and operation-queue path. The store
holds non-secret fields only; passwords never touch TOML.

### 1.2 SMB / NFS — assisted OS mounts only

ADR-0038 decided against an in-app SMB client for MVP: no GPL `libsmbclient`, no
0.x pure-Rust SMB crate in the default build. Instead `crates/helm-platform/src/drives.rs`
enumerates what the OS already mounted — Linux `/proc/mounts`, macOS `mount(8)`,
Windows drive types and UNC roots — classifies network filesystems as
`VolumeKind::Network`, and Helm lists them as `LocationKind::Network` opened
through `LocalProvider`.

Consequence in the product today: the user mounts the share outside Helm, then
opens it from **Alt+F1/F2**. There is no in-app "connect to `\\nas\share`".

### 1.3 Discovery — headless and desktop

`crates/helm-platform/src/discovery.rs` performs a **one-shot** mDNS/DNS-SD browse
via `mdns-sd` (pinned `=0.19.1`) behind a portable `DiscoveryProbe` trait, with
`FakeDiscovery` as the socket-free CI path (ADR-0039). It browses exactly two
service types:

- `_smb._tcp.local.` — OS-mount hint, correlated against mounted network Locations
- `_sftp-ssh._tcp.local.` — connect target for `locations.connect`

`crates/helm-core/src/locations.rs:185` maps a `DiscoveredService` into a
`DiscoveredLocationCandidate`. Per ADR-0039, **candidates are not Locations** —
discover never auto-registers anything.

Alt+F1/F2 renders mounted and saved rows first, then runs `locations.discover` and
reads the bounded `Query::DiscoveredLocations` cache. Successful SMB/SFTP candidates
remain visible beside typed partial browse errors. This is one-shot discovery each
time the menu opens, not a background or continuous browser. `helm-cli discover`
remains the headless path.

An SFTP candidate opens the existing connection form with nickname, host, and port
prefilled; it does not fill credentials or save anything. A correlated SMB candidate
opens its already-mounted Network Location. An unmounted SMB candidate is inert and
says **Mount with OS**.

### 1.4 Where remote-ness shows in the UI

`crates/helm-core/src/provider_identity.rs` projects the pane's provider into
`ProviderKind` + label + capacity. The desktop renders it as a small chip in the
pane header (`FilePanel.tsx:560`) with a per-kind Phosphor glyph
(`panel/paneLocations.ts`). The Alt+F1/F2 drive menu groups rows into
System / Local / Network / Remote / Connections (`overlays/locations.ts:64`).

Network and SFTP chips now use a remote-family accent. Core labels a saved SFTP mount
with its nickname and a direct mount with `user@host` (including a non-default port),
including below nested remote paths. The frontend selects the accent from provider kind;
it does not compose remote identity.

---

## 2. Gaps

| # | Gap | Evidence |
| - | --- | -------- |
| G1 | Resolved in slice 1: desktop Locations runs one-shot discovery and renders a Discovered section. | `LocationsOverlay.tsx`, `locations.ts` |
| G2 | Resolved in slice 2: SFTP pane chrome uses a saved nickname or direct server identity. | `provider_identity.rs`, `workspace/connections.rs` |
| G3 | Resolved in slice 3: cached drive inspection maps Network rows to Available, Unavailable, or Unknown. | `availability.rs`, `drives.rs` |
| G4 | Resolved in slice 2: Network/SFTP chips have remote-family accents. | `styles/base.css`, `FilePanel.tsx` |
| G5 | One-shot browse cannot back a live UI: a NAS that wakes 3 s after the menu opens never appears. | ADR-0039 "continuous browse — deferred" |
| G6 | Only two service types browsed; plain Windows shares often do not advertise over mDNS at all. | `discovery.rs` `SERVICE_TYPE_*` |
| G7 | `auto_reconnect` is stored but session restore drops remote tabs to a local root. | `connections.rs` field vs. [user-guide.md](user-guide.md) § Honest limits |

G5–G7 remain later work. In particular, a one-shot result is not continuous status,
and `auto_reconnect` still does not restore remote tabs.

---

## 3. Proposal — automatic discovery

### 3.1 Widen the browse (additive, no architecture change)

Add service types to the existing probe, keeping the ADR-0039 rule that
candidates are never auto-registered:

| Service type | Yields |
| ------------ | ------ |
| `_afpovertcp._tcp` | Apple file sharing |
| `_nfs._tcp` | NFS exports |
| `_webdav._tcp` / `_webdavs._tcp` | WebDAV endpoints (feeds roadmap R12) |
| `_ftp._tcp` | FTP hosts |
| `_device-info._tcp` | Model/vendor string for a human label ("Synology DS920+") |

Same trait, same `FakeDiscovery` fixture shape, same per-type partial-error
reporting — a dead type must never discard resolved services.

### 3.2 Add a second probe for non-mDNS hosts

Most consumer NAS boxes advertise over mDNS; plain Windows file servers often do
not. Add `WsDiscoveryProbe` — WS-Discovery, SOAP-over-UDP multicast to
`239.255.255.250:3702` — behind the **same** `DiscoveryProbe` trait, and merge
snapshots. One protocol failing must not blank the list.

Keeps the ADR-0039 boundary: multicast and `#[cfg(target_os)]` stay inside
`helm-platform`.

### 3.3 Continuous browse (supersedes part of ADR-0039)

ADR-0039 deferred continuous browse deliberately, when the only consumer was a
CLI. A live drive menu changes that calculus. Proposal:

- Background browse task owned by `Workspace`, emitting a `LocationsChanged`-style
  event when the candidate set changes.
- Keep the existing one-shot `browse(timeout)` as the CLI and test path — the
  trait does not change, the caller does.
- Bounded candidate set and debounced events, per P1 (frontends hold windows,
  not full listings).

**Needs an ADR** superseding ADR-0039's "continuous browse — deferred" bullet.

### 3.4 How search works

One search box over a merged, ranked list — no separate "network search" mode.
Ranking is by source tier first, then substring match, extending
`filterLocationItems` (`overlays/locations.ts:51`):

1. **Saved connections** — nickname, host, username. The user typed these; they win.
2. **Mounted locations** — label, root path, UNC.
3. **Live discovered candidates** — instance name, host, `_device-info` model.
4. **Literal input** — typing `\\nas\media`, `sftp://user@host:2222/path`, or a bare
   IP synthesises a "connect to this" row.

**Never block the list on the network.** Saved and mounted rows render instantly;
discovered rows stream in with a spinner on that section header only.

---

## 4. Shipped UX and later mount work

### 4.1 Where they are visible

The Alt+F1/F2 drive menu now appends **Discovered** after mounted and saved rows.
Every row says what Enter will do:

```
Network
  > nas-media (/mnt/nas)          2.1 TiB free of 4.0 TiB    Open
Remote
  > user@nas.local:/media         Connected                  Open
Connections
  > work-box                      Disconnected               Connect
Discovered  (browsing...)
  > office-nas       _smb._tcp    nas.local:445              Open mounted share
  > new-nas          _smb._tcp    new.local:445              Mount with OS
  > pi.local         _sftp-ssh    pi.local:22                 Set up SFTP
```

Mounted SMB opens immediately. SFTP opens an unsaved prefilled connection form.
Unmounted SMB is informational; assisted mounting remains a later slice.

### 4.2 Connecting from a discovered host

Enter on an SFTP candidate opens the connection form prefilled with host, port,
and a nickname derived from the DNS-SD instance name. The user supplies username
and password, nothing else.

The form follows the existing explicit Save action. Discovery finding a box on the
LAN is not consent to store it, so no record or credentials are created automatically.

### 4.3 Mounting a discovered SMB share

ADR-0038's boundary is worth keeping: Helm consumes mounts, it does not own mount
privilege or policy. But "go mount it yourself" is a dead end inside a dialog.
Proposed middle ground:

- Show the exact platform-specific mount command, with copy-to-clipboard.
- Offer **Open in system file manager**, handing `smb://host/share` to
  `xdg-open` / Finder / Explorer. The OS handles auth and mounting; Helm's
  `DriveCache` picks the result up on next refresh.

That is assistance without Helm holding credentials it has no way to manage.
**Needs a decision** on whether shelling out to the platform opener crosses
ADR-0038's "Helm shells out to mount — rejected" line. The distinction being
proposed: Helm never invokes `mount`; it hands a URL to the desktop environment.

### 4.4 Manual add stays first-class

The connection manager form remains canonical. Add a URL/UNC bar above it that
parses `sftp://user@host:2222/path` and `\\server\share` into a filled form.
Power users type; everyone else picks a row from Discovered.

### 4.5 Availability shipped; reconnect remains later

- Native drive enumeration now caches access inspection. A successful Network
  inspection projects **Available**, a deterministic access failure projects
  **Unavailable** while retaining the row and typed error, and absent or inconclusive
  evidence stays **Unknown**. Queries never probe the mount again.
- **Honour `auto_reconnect` on session restore** (G7), replacing today's silent
  fallback to a local root. Failure must be visible, not a silent redirect.

---

## 5. Shipped pane identity and later status work

The information is already correct; it is just quiet. Three changes, cheapest
first.

**5.1 Shipped: accent the provider chip for non-local panes.** Network and SFTP
share one remote-family accent; Local/System keep the muted treatment.

**5.2 Shipped: name the actual server.** Saved mounts use the connection nickname;
direct mounts use `user@host` and include a non-default port. Label stays core-owned.

**5.3 Tint the pane edge.** A 2px top border on the pane in the remote accent
colour reads peripherally, from across the room, in a way a chip does not. The
chip stays as the labelled explanation; the border is the ambient signal.

**5.4 Remote status line.** `- user@nas.local · SFTP · 12 ms`, amber during
reconnect, red on drop. `SftpProvider` already tracks reconnect state per
ADR-0036; none of it is surfaced today.

---

## 6. Proposed sequence

| Order | Slice | Size | Blocks on |
| ----- | ----- | ---- | --------- |
| 1 | Wire `locations.discover` into the drive menu (Discovered section, §4.1) | **Shipped** | — |
| 2 | Accent chip + real server name in pane chrome (§5.1, §5.2) | **Shipped** | — |
| 3 | Cached network-location availability (§4.5) | **Shipped** | — |
| 4 | Continuous browse + `LocationsChanged` events (§3.3) | Medium | New ADR superseding ADR-0039 |
| 5 | Extra service types + WS-Discovery probe (§3.1, §3.2) | Medium | Slice 4 (a live list makes them worth having) |
| 6 | Assisted-mount dialog (§4.3) | Small | Decision on the ADR-0038 boundary |
| 7 | `auto_reconnect` on session restore (§4.5) | Medium | Nothing; interacts with slice 3 |

Slices 1–3 are shipped. Continuous discovery, assisted SMB mount, session reconnect,
and remote reconnect/status chrome remain later slices. Slices 4 and 6 change recorded
decisions and want ADRs written first.

---

## 7. Open decisions

1. **Does handing `smb://` to the platform opener violate ADR-0038?** Proposed
   reading: no — Helm never invokes `mount` and never holds SMB credentials.
   Needs an explicit call either way.
2. **Continuous browse cost.** Multicast traffic and wake behaviour on battery;
   should the background browse pause when no drive menu has been opened recently?
3. **Do discovered candidates belong in the command palette**, or only in the
   drive menu? Palette inclusion makes them fuzzy-findable but risks
   network-latency rows in a surface expected to be instant.
4. **WebDAV**: discovery-only for now, or the first step toward roadmap R12
   (cloud VFS via OpenDAL)? Browsing a `_webdav._tcp` hit implies a provider that
   does not exist yet.
