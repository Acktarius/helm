## ADDED Requirements

### Requirement: Connection Manager stores FTP/FTPS and WebDAV records without plaintext secrets
`connections.toml` SHALL support saved connection records for protocols `ftp`, `ftps` (with `tls_mode`), and `webdav` (with `base_url` / scheme and path) using stable record IDs. Passwords and bearer tokens MUST NEVER be written to `connections.toml` and SHALL live solely in the OS credential store under `helm.ftp` / `helm.webdav` on explicit user consent. Older `connections.toml` files without these protocols SHALL continue loading unchanged.

#### Scenario: Saved FTPS and WebDAV connections round-trip without writing secrets
- **WHEN** an FTPS connection and a WebDAV connection are saved with `store_secret = true`
- **THEN** `connections.toml` records host, port, username, protocol, and TLS/path metadata while passwords exist only in the credential store
