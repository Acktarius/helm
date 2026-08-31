## Context

Helm already has a portable one-shot `DiscoveryProbe`, a socket-free fake, a
workspace-owned continuous worker, a bounded cache, and a live desktop consumer.
Production currently constructs only `MdnsDiscoveryProbe`, and core maps only SMB
and SFTP records. The next slice must add protocol inputs without moving network
I/O into core or teaching frontends to merge network state.

WS-Discovery is generic device discovery. Helm specifically needs Microsoft
Publication Services computers (`pub:Computer`), not every responding printer,
camera, or scanner. Probe responses can name a physical XAddr, but this slice must
not follow it for metadata because that adds HTTP, trust, and server-side request
forgery concerns to a bounded multicast browse.

## Goals / Non-Goals

**Goals:**

- Browse AFP, NFS, WebDAV, secure WebDAV, FTP, and device-info DNS-SD types.
- Discover Publication Services computers through bounded WS-Discovery.
- Merge independent protocol snapshots without exceeding the caller's deadline.
- Preserve successful results beside per-type and per-protocol failures.
- Show truthful advisory rows for protocols Helm cannot open itself.
- Enrich service labels from matching device-info records.
- Keep the existing continuous desktop and one-shot CLI lifecycle split.

**Non-Goals:**

- AFP, NFS, WebDAV, or FTP providers.
- Automatic registration, mount, authentication, save, or external launch.
- WS-MetadataExchange HTTP requests or share enumeration.
- Generic WSD printer, scanner, camera, or media-device discovery.
- IPv6 multicast, discovery proxies, directed probes, or cross-subnet discovery.
- New settings or battery/sleep policy.

## Decisions

### Keep one portable probe and add a production composite

`CompositeDiscoveryProbe` owns two `Arc<dyn DiscoveryProbe>` children and runs
them concurrently with the same caller-provided timeout. It joins both bounded
calls, merges services/errors, and removes exact duplicates deterministically.
`LanDiscoveryProbe` constructs the production mDNS and WSD children. Desktop and
CLI defaults switch to `LanDiscoveryProbe`; injected fixtures remain unchanged.

Sequential composition was rejected because it doubles the observable timeout.
Adding protocol methods to `DiscoveryProbe` was rejected because core only needs
one bounded snapshot and must remain unaware of network protocols.

### Expand DNS-SD additively and treat device-info as metadata

`MdnsDiscoveryProbe` starts all eight service-type browses under one shared
deadline. Each channel keeps its own typed failure, and one dead type cannot erase
another's resolved services. `_device-info._tcp` records enter the platform
snapshot but core consumes them as same-host metadata before candidate mapping.
They never become standalone rows.

Core uses case-insensitive, trailing-dot-free host keys. A device-info record may
replace a machine-like label only when a non-empty model/vendor TXT value exists;
the service instance name remains the fallback. No fuzzy cross-host matching is
allowed.

### Probe only Microsoft Publication Services computers

`WsDiscoveryProbe` sends a SOAP-over-UDP Probe for the Microsoft
`pub:Computer` type to IPv4 `239.255.255.250:3702`. It accepts only bounded
ProbeMatch datagrams whose `RelatesTo` matches this probe and whose Types include
the Publication Services computer QName. It derives the host from a valid HTTP(S)
XAddr host or, failing that, the UDP source IP. It does not fetch metadata.

Each accepted computer becomes one synthetic platform service with a distinct
WS-Discovery service identifier, conventional SMB port 445, and non-secret TXT
provenance. Core maps it to an OS-mount advisory kind, not a correlated SMB share.
The UI therefore says `Mount with OS`; it never says that a share was found.

Supporting the older Microsoft 2005/04 discovery envelope is the primary target;
the parser also accepts OASIS 2009/01 ProbeMatch element names by local name. The
initial sender emits the Microsoft-compatible form used by Publication Services.

### Bound parsing and network work

The WSD backend uses a maximum 32 KiB datagram, at most 128 accepted matches, a
read deadline derived from the supplied timeout, multicast TTL 1, and one request
identifier. Malformed, unrelated, oversized, non-computer, or hostless responses
are ignored rather than turned into false candidates. Socket setup/send/read
failures become a typed backend error while already accepted matches remain.

`quick-xml` 0.41 becomes a direct `helm-platform` dependency for streaming XML
parsing; it is already present in the lockfile. Workspace `rand` supplies the
unpredictable request identifier. No entity resolver, DOM, or URL-fetching library
is introduced.

### Add two advisory API kinds

The shared `DiscoveredKind` enum gains `os_mount` and `external` beside `smb` and
`sftp`. AFP, NFS, and WSD computers map to `os_mount`; WebDAV, WebDAVS, and FTP map
to `external`. The core-owned hint says what the row means. All new kinds have no
Location id and no executable command.

A single generic `other` kind was rejected because it cannot distinguish an OS
mount path from a protocol requiring another client. Per-protocol enum variants
were rejected because the service type already carries that fact and would turn
every future advertisement into API churn.

### Extend the existing desktop product loop

The networking autorun injects the real composite type with deterministic child
probes. A later mDNS snapshot supplies an SFTP service, one extra protocol, and
device-info; a WSD child supplies a Publication Services computer and a typed
partial failure. The still-open real Locations menu must render enriched and
advisory rows, keep them inert, and preserve the existing real SFTP prefill action.
The success token is printed only after Rust independently verifies the merged
fresh-query result and the frontend reports the rendered facts.

## Risks / Trade-offs

- **Default-route multicast misses another adapter** → document IPv4/link-local
  scope; per-interface fan-out remains a later measured improvement.
- **A Publication Services computer exposes no SMB share** → label it only as an
  OS-mount hint and never correlate or auto-open it.
- **XAddr is attacker-controlled** → parse only its host, accept only HTTP(S),
  never issue an HTTP request, and fall back to the datagram source.
- **Two backends race or reorder rows** → merge through deterministic sort/dedupe
  before the existing core cap and generation comparison.
- **More DNS-SD channels consume the same timeout** → browse concurrently and
  preserve the shared deadline rather than granting each type a full timeout.
- **Additive enum variants break exhaustive consumers** → update Rust, schema,
  generated TypeScript, CLI, desktop, TUI, and snapshots in one change.

## Migration Plan

No persisted data changes. Ship the new enum variants, mappings, composite probe,
callers, and frontend handling together. Rollback restores the mDNS-only default
and removes the additive advisory variants; stored Locations and saved connections
are unaffected.

## Open Questions

None for Slice 5. Metadata fetches, IPv6/per-interface multicast, actual protocol
providers, and assisted mounting remain later changes.

