# 0089. Composite LAN discovery bounds Publication Services probes

- **Status**: Accepted
- **Date**: 2026-08-31
- **Area**: helm-platform / helm-core / frontend API / LAN discovery
- **Related**: openspec/changes/archive/2026-08-31-networking-broader-discovery/,
  ADR-0039, ADR-0086, ADR-0038

## Context

Helm's portable `DiscoveryProbe` and workspace-owned discovery lifecycle already
provide bounded one-shot and continuous browsing. Production currently probes
only SMB and SFTP over DNS-SD. Broader DNS-SD services and Windows computers
need to enter the same bounded snapshot without moving network I/O into core,
turning generic WS-Discovery devices into false candidates, or trusting an
advertised metadata endpoint.

## Decision

Keep one portable `DiscoveryProbe`. The production LAN probe composes DNS-SD and
WS-Discovery child probes concurrently under the same caller timeout, then
merges their bounded successes and typed partial errors deterministically.
Desktop keeps the workspace-owned continuous lifecycle from ADR-0086, while the
CLI keeps its finite one-shot browse.

The WS-Discovery child sends an IPv4 SOAP-over-UDP probe for Microsoft
Publication Services `pub:Computer`. It accepts only bounded ProbeMatches that
relate to that request and include that type; generic WSD devices are ignored.
It derives a safe host from a valid HTTP(S) XAddr or the datagram source, but
never fetches the XAddr or any metadata endpoint. A match is an OS-mount hint,
not proof that the computer advertises an SMB share.

Expose `os_mount` and `external` as distinct advisory candidate kinds. AFP, NFS,
and WSD computers map to `os_mount`; WebDAV, secure WebDAV, and FTP map to
`external`. Neither kind performs a command, registers a Location, mounts,
connects, saves, or launches an external client. Matching `_device-info` records
may enrich labels for services on the same normalized host, but never become
standalone candidates. ADR-0039's candidate-not-Location boundary and ADR-0086's
workspace lifecycle remain in force.

Parse WS-Discovery XML directly in `helm-platform` with `quick-xml` 0.41, using
workspace `rand` for request identifiers. Do not introduce an entity resolver,
DOM, URL-fetching client, or another discovery boundary.

## Alternatives considered

- **Add protocol methods to `DiscoveryProbe`** — rejected because core needs one
  bounded snapshot and must not know which network protocols produced it.
- **Run child probes sequentially** — rejected because one browse could consume
  two caller timeouts instead of one.
- **Accept generic WS-Discovery devices or fetch XAddr metadata** — rejected
  because unrelated devices would become false candidates and an
  attacker-controlled URL would add HTTP trust and server-side request forgery
  risk.
- **Use one generic advisory kind** — rejected because an OS-mount hint and a
  service requiring an external client require different truthful guidance.

## Consequences

### Positive

- DNS-SD and Publication Services results share the existing portable, fakeable
  discovery boundary and one timeout.
- Independent protocol failures do not erase successful candidates.
- Unsupported services are labelled by the action Helm can truthfully suggest.
- WS-Discovery parsing performs no follow-up network request.

### Negative

- The default LAN browse now opens two multicast protocol paths and must bound,
  merge, and report both.
- IPv4 link-local multicast can miss computers on other interfaces or subnets.
- `quick-xml` becomes a direct `helm-platform` dependency.

### Neutral

- Helm still gains no AFP, NFS, WebDAV, FTP, or in-app SMB provider.
- A discovered computer may expose no SMB share; Helm does not correlate or
  auto-open it as one.
- Stored Locations, saved connections, and discovery ownership do not change.

## References

- Archive: openspec/changes/archive/2026-08-31-networking-broader-discovery/
- Design: openspec/changes/archive/2026-08-31-networking-broader-discovery/design.md
- WS-Discovery capability: openspec/specs/ws-discovery/spec.md
- DNS-SD discovery capability: openspec/specs/mdns-discovery/spec.md
