## ADDED Requirements

### Requirement: API represents FTP/FTPS and WebDAV protocol options
`helm-api` SHALL add `Ftp`, `Ftps`, and `WebDav` variants to remote protocol enums and non-secret protocol options (`tls_mode`, `base_path`, `unencrypted`) on connection/location snapshots, guarded by the API schema snapshot.

#### Scenario: API snapshot covers FTP/FTPS and WebDAV connection shapes
- **WHEN** `helm-api` schema snapshot tests run
- **THEN** the additive protocol enums and `ConnectionInfo` shapes match the committed snapshot
