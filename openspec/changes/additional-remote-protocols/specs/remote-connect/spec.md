## ADDED Requirements

### Requirement: Remote connect supports FTP/FTPS and WebDAV through bounded attempts
`connections.attempt.begin` and `locations.connect` SHALL accept `ftp`, `ftps`, and `webdav` connections using the existing bounded, cancellable attempt lifecycle, coalescing keys, credential-resolution order (explicit → keychain → typed `CredentialsRequired`), and local-first reconnect-on-open behavior (`ADR-0114` / `ADR-0115`).

#### Scenario: Headless CLI connects and lists an FTPS and WebDAV location
- **WHEN** `helm-cli` connects to the embedded FTPS or WebDAV fixture and lists its root
- **THEN** the remote location mounts cleanly and `helm-cli` returns the expected directory entries
