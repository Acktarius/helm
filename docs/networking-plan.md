# Networking plan — discovery, connections, and remote-pane UX

- **Status**: Proposal (not committed scope)
- **Date**: 2026-08-30
- **Area**: `helm-platform` discovery/drives · `helm-core` locations/connections ·
  `helm-desktop` drive menu + pane chrome
- **Related**: ADR-0032, ADR-0034, ADR-0036, ADR-0037, ADR-0038, ADR-0039,
  ADR-0040, ADR-0056, ADR-0076 · [roadmap.md](roadmap.md) R12 ·
  [user-guide.md](user-guide.md) § Connections and network locations

This document records where Helm's networking stands today, the gaps that block a
good "find and use a NAS" experience, and a proposed sequence for closing them.
It proposes; it does not commit. Items that change a recorded decision are called
out explicitly and need an ADR before code.

---

## 1. Where networking stands today

Two separate paths that never meet: SFTP is a real in-app provider, SMB/NFS is an
OS concern, and discovery exists but only the CLI can reach it.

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

### 1.3 Discovery — implemented, headless-only

`crates/helm-platform/src/discovery.rs` performs a **one-shot** mDNS/DNS-SD browse
via `mdns-sd` (pinned `=0.19.1`) behind a portable `DiscoveryProbe` trait, with
`FakeDiscovery` as the socket-free CI path (ADR-0039). It browses exactly two
service types:

- `_smb._tcp.local.` — OS-mount hint, correlated against mounted network Locations
- `_sftp-ssh._tcp.local.` — connect target for `locations.connect`

`crates/helm-core/src/locations.rs:185` maps a `DiscoveredService` into a
`DiscoveredLocationCandidate`. Per ADR-0039, **candidates are not Locations** —
discover never auto-registers anything.

The command `locations.discover` is registered in
`crates/helm-core/src/workspace/commands.rs:485`. **No frontend dispatches it.**
Only `helm-cli discover` (`apps/helm-cli/src/lib.rs:5281`) does.

### 1.4 Where remote-ness shows in the UI

`crates/helm-core/src/provider_identity.rs` projects the pane's provider into
`ProviderKind` + label + capacity. The desktop renders it as a small chip in the
pane header (`FilePanel.tsx:560`) with a per-kind Phosphor glyph
(`panel/paneLocations.ts`). The Alt+F1/F2 drive menu groups rows into
System / Local / Network / Remote / Connections (`overlays/locations.ts:64`).

---

## 2. Gaps

| # | Gap | Evidence |
| - | --- | -------- |
| G1 | Discovery has no GUI. The command exists and only the CLI calls it. | `workspace/commands.rs:485` vs. no frontend reference |
| G2 | An SFTP pane's chip reads the literal string `"SFTP"` — not *which* server. Two remote panes are indistinguishable. | `provider_identity.rs:33` returns a constant fallback |
| G3 | Network locations are hardcoded to `LocationAvailability::Unknown` — never probed. A dead mapped drive looks the same as a healthy NAS. | `crates/helm-core/src/availability.rs:13` |
| G4 | The provider chip shares muted breadcrumb styling — no accent, easy to miss. `panel__find-badge` already proves the loud-chip pattern in the same header. | `styles/base.css:671` vs. `panel__find-badge` |
| G5 | One-shot browse cannot back a live UI: a NAS that wakes 3 s after the menu opens never appears. | ADR-0039 "continuous browse — deferred" |
| G6 | Only two service types browsed; plain Windows shares often do not advertise over mDNS at all. | `discovery.rs` `SERVICE_TYPE_*` |
| G7 | `auto_reconnect` is stored but session restore drops remote tabs to a local root. | `connections.rs` field vs. [user-guide.md](user-guide.md) § Honest limits |

G2, G3, and G4 are correctness-of-perception problems: the pane does not clearly
say what it is pointed at. That is the highest-risk gap here — it is the "which
pane am I deleting from" hazard.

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

## 4. Proposal — UX for using network drives and servers

### 4.1 Where they are visible

The Alt+F1/F2 drive menu is already the right home. Add one section,
**Discovered**, always last and visually lighter, with every row labelled by what
Enter will do:

```
Network
  > nas-media (/mnt/nas)          2.1 TiB free of 4.0 TiB    Open
Remote
  > user@nas.local:/media         Connected                  Open
Connections
  > work-box                      Disconnected               Connect
Discovered  (browsing...)
  > Synology DS920+  _smb._tcp    192.0.2.20               Mount...
  > pi.local         _sftp-ssh    192.0.2.40:22            Connect...
```

The ellipsis carries real meaning: `Open` navigates immediately, `Connect...` and
`Mount...` open a prefilled dialog. `LocationStripItem` already models
`action: "open" | "connect" | "none"` — this adds a fourth variant plus a
`"mount"` action, and `confirmCommand` gains the matching branches.

### 4.2 Connecting from a discovered host

Enter on an SFTP candidate opens the connection form prefilled with host, port,
and a nickname derived from the DNS-SD instance name. The user supplies username
and password, nothing else.

On success, **offer** "Save this connection" — do not persist silently.
Discovery finding a box on the LAN is not consent to store it.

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

### 4.5 Two honesty fixes while in here

- **Probe network-location reachability** instead of hardcoding `Unknown` (G3):
  a cheap `metadata`/`statfs` under the existing listing deadline, cached, so a
  disconnected mapped drive reads "Unavailable". Keep `Unknown` as the honest
  answer when the probe itself is inconclusive — the user guide's
  "availability unknown is not the same as offline" contract still holds.
- **Honour `auto_reconnect` on session restore** (G7), replacing today's silent
  fallback to a local root. Failure must be visible, not a silent redirect.

---

## 5. Proposal — a networked pane says so at a glance

The information is already correct; it is just quiet. Three changes, cheapest
first.

**5.1 Accent the provider chip for non-local panes.** `panel__find-badge` already
proves the pattern in the same header row. Apply accent treatment when
`provider_kind` is `Network` or `Sftp` (later `Webdav`), with a distinct hue per
remote family and today's muted styling retained for `Local`/`System`. One CSS
rule keyed on the existing `data-icon` attribute.

**5.2 Name the actual server** (fixes G2). Return the connection nickname — or
`user@host` — instead of the constant `"SFTP"`. The SFTP mount already knows its
host, port, and remote root; thread that into `ProviderIdentity` rather than
falling through to `fallback(ApiProviderKind::Sftp, "SFTP")`. Label stays
core-owned per the existing split (core owns the string, the frontend owns only
the icon).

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
| 1 | Wire `locations.discover` into the drive menu (Discovered section, §4.1) | Medium, mostly frontend | Nothing — backend is done |
| 2 | Accent chip + real server name in pane chrome (§5.1, §5.2) | Small | Nothing |
| 3 | Network-location availability probing (§4.5) | Small–medium | Nothing |
| 4 | Continuous browse + `LocationsChanged` events (§3.3) | Medium | New ADR superseding ADR-0039 |
| 5 | Extra service types + WS-Discovery probe (§3.1, §3.2) | Medium | Slice 4 (a live list makes them worth having) |
| 6 | Assisted-mount dialog (§4.3) | Small | Decision on the ADR-0038 boundary |
| 7 | `auto_reconnect` on session restore (§4.5) | Medium | Nothing; interacts with slice 3 |

Slices 1–3 need no decision reversals and deliver the visible product win.
Slices 4 and 6 change recorded decisions and want ADRs written first.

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
