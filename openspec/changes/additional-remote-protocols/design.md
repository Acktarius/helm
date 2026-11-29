## Context

See `proposal.md` — Why and `docs/roadmap.md` R12. Helm's remote architecture is already protocol-agnostic above `VfsProvider`: `Locations`, `MountTable`, `ConnectionManager` (ADR-0040 / ADR-0113), bounded connection attempts (ADR-0114), local-first remote restore (ADR-0115), OS keychain storage (ADR-0037), and `helm-ops` cross-mount transfers (ADR-0035) all plug directly into `VfsProvider` (ADR-0005).

## Goals / Non-Goals

**Goals:**
- Deliver first-class FTPS/FTP and WebDAV providers that pass the shared `helm-vfs` conformance suite (ADR-0015) and work seamlessly with browsing, F3 Viewer, Find, Compare/Sync, and queued `helm-ops` transfers.
- Enforce secure defaults: FTPS defaults to Explicit TLS with certificate verification; WebDAV defaults to HTTPS with certificate verification; plain FTP / plain HTTP require explicit user choice and are clearly badged in pane chrome.
- Never write passwords to `connections.toml` or logs (all secrets live strictly in the OS keychain on explicit user consent).

**Non-Goals:**
- Changing SMB's OS-assisted architecture (SMB remains OS-assisted per ADR-0038 / ADR-0095).
- Cloud object-storage protocols (S3, Google Drive, OneDrive, rclone bridge) — tracked separately as a later R12 stage because OAuth flows, eventual consistency, and bucket-object semantics require a distinct design.
- Active-mode FTP port forwarding (passive `PASV`/`EPSV` mode only for reliability behind NAT/firewalls).

## Decisions

1. **Both providers implement the synchronous `VfsProvider` trait directly (ADR-0005).**
   - *Rationale:* Keeps `helm-core` and `helm-ops` free of async-runtime coupling. Internally each provider may own a private runtime/blocking client handle just like `SftpProvider`, keeping threading owned by the engine/provider boundary.

2. **No silent TLS downgrade.**
   - *Rationale:* Selecting `ftps://` (or `tls_mode = "explicit"` / `"implicit"`) MUST fail with a typed TLS/certificate error if the server refuses TLS or presents an untrusted certificate, rather than falling back to plaintext FTP. Plain `ftp://` and `http://` WebDAV require explicit selection and display an unmistakable unencrypted indicator in the connect form and pane chrome.

3. **Staged atomic publish semantics adapted honestly to protocol capabilities.**
   - *Rationale:*
     - FTP/FTPS: upload to a hidden sibling temp name in the target directory and issue `RNFR`/`RNTO` rename on commit (matching `LocalProvider`/`SftpProvider` staging); if the server refuses atomic overwrite-rename, fail cleanly or report `atomic_publish: false` truthfully per ADR-0015.
     - WebDAV: `PUT` to a staged temp resource + `MOVE` with `Overwrite: T` when supported; where servers disallow `MOVE` overwrite or staging, declare capabilities accurately and never fake atomicity.

4. **Embedded deterministic fixtures for CI reliability (P4).**
   - *Rationale:* Just as `SftpProvider` ships an embedded SSH/SFTP test fixture (ADR-0081 / `sftp-key-agent-sign-in`), FTP/FTPS and WebDAV ship local loopback test fixtures in `helm-vfs` so conformance, reconnect, fault injection, and `helm-cli` product-loop tests run offline and deterministically without external servers.

## Risks / Trade-offs

- [Legacy FTP servers vary wildly in `LIST` output formats when `MLSD` is unsupported] → Prefer RFC 3659 `MLSD` first, fall back to a well-tested Unix/DOS `LIST` parser with fuzz/regression fixtures, and treat unparseable timestamps honestly as `None` instead of fabricating epoch zero.
- [New TLS/HTTP/FTP crates increase compile time and audit surface] → Evaluate lightweight, rustls-backed crates (`suppaftp` with rustls, `ureq` or existing workspace HTTP stack) against `docs/tech-stack.md` and record a dedicated ADR before adding dependencies.
- [WebDAV servers (Nextcloud, Apache `mod_dav`, IIS, Synology) differ in XML namespaces and `PROPFIND` quirks] → Test against fixtures capturing representative XML namespace variations (`D:`, `d:`, default xmlns) with strict size-bounded XML parsing (preventing billion-laughs / XXE).
