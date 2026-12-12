# 0194. Keep FTP and WebDAV transports behind the synchronous VFS

- **Status**: Accepted
- **Date**: 2026-12-12
- **Area**: Remote files
- **Related**: ADR-0005, ADR-0015, [additional-remote-protocols](../../openspec/changes/archive/2026-12-12-additional-remote-protocols/proposal.md)

## Context

Both protocols need verified TLS, bounded metadata parsing and streaming transfers. Legacy FTP servers can refuse TLS, return an unrelated passive host or implement rename as replacement. WebDAV servers can redirect requests or send arbitrary XML.

## Decision

Keep both transports behind the synchronous VFS. Use rustls 0.23 with WebPKI roots and a small FTP command set. Apply the same TLS policy to control and data connections. Withhold credentials until the configured TLS negotiation completes.

Reuse reqwest 0.13 with blocking and rustls support for WebDAV. Disable automatic redirects. Retry a collection request only for a permanent redirect to the same URL with a trailing slash. Parse bounded multistatus documents with roxmltree 0.21, DTD processing disabled and a node limit. Use rcgen only in the test harness to create an isolated loopback trust root.

## Alternatives considered

- A client such as suppaftp would handle more FTP commands. The small command set gives Helm direct control over implicit and explicit negotiation, passive peer pinning, response limits and the final transfer acknowledgement.
- A separate client such as ureq would add another HTTP stack. Reqwest already supports streaming HTTP requests and authentication.
- A streaming XML parser would reduce tree storage. A bounded, namespace-aware tree simplifies checking each successful property group against the requested path.

## Consequences

### Positive

A verified connection never retries in clear text. Transport errors omit server replies and credentials.

### Negative

Both providers use private temporary files for incremental writes, then stream the contents to a random sibling and rename it. This costs local disk space and delays network upload until finish.

### Neutral

The VFS advertises no server-independent atomicity guarantee. Helm maintains the FTP reply and listing parsers.

## References

- [Archived change](../../openspec/changes/archive/2026-12-12-additional-remote-protocols/proposal.md)
- [FTP provider](../../openspec/specs/ftp-provider/spec.md)
- [WebDAV provider](../../openspec/specs/webdav-provider/spec.md)
