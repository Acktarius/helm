# 0194. Keep FTP and WebDAV transports behind the synchronous VFS

- **Status**: Accepted
- **Date**: 2026-12-12
- **Area**: Remote files
- **Related**: ADR-0005, ADR-0015, additional-remote-protocols

## Context

Both protocols need verified TLS, bounded metadata parsing and streaming transfers. Legacy FTP servers can refuse TLS, return an unrelated passive host or implement rename as replacement. WebDAV servers can redirect requests or send arbitrary XML.

## Decision

Use rustls 0.23 with WebPKI roots and a small synchronous FTP command set. We considered suppaftp, but need control over both implicit and explicit negotiation, passive peer pinning, response limits and the final transfer acknowledgement. Keep the data and control channels under the same TLS policy. Refuse credentials until the configured TLS negotiation completes.

Reuse reqwest 0.13 with blocking and rustls support for WebDAV. It handles streaming HTTP framing and authentication without another HTTP stack such as ureq. Disable redirects. Parse bounded multistatus documents with roxmltree 0.21, DTD processing disabled and a node limit. Its namespace-aware tree simplifies checking each successful property group against the requested path. Use rcgen only in the test harness to create an isolated loopback trust root.

## Consequences

Both providers use private temporary files for incremental writes, then stream the contents to a random sibling and rename it. This costs local disk space and delays network upload until finish. No server-independent atomicity guarantee is advertised. A verified connection never retries in clear text. Transport errors omit server replies and credentials.
