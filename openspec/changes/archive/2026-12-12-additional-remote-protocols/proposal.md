## Why

Total Commander's built-in remote client covers FTP/FTPS and WebDAV alongside SFTP and SMB, and many web hosts, NAS devices, Nextcloud/OwnCloud servers, and legacy telecom/vendor dropboxes still expose FTP/FTPS or WebDAV rather than SFTP (`docs/roadmap.md` R12). Helm currently ships built-in SFTP and OS-assisted SMB, leaving FTP/FTPS and WebDAV users without native remote browsing and queued transfers.

## What Changes

- **Built-in FTP / FTPS `VfsProvider` (`ftp-provider`):**
  - Synchronous, object-safe `VfsProvider` in `helm-vfs` supporting FTPS (Explicit TLS default, Implicit TLS option) and explicit opt-in plain FTP (`tls_mode = "explicit" | "implicit" | "none"` — never silently downgrading FTPS to plaintext!), passive mode, UTF-8 / MLSD listing with fallback parser, streaming reads/writes with staged atomic publish where supported, offset resume on reconnect, and OS keychain password storage.
- **Built-in WebDAV (HTTPS / HTTP) `VfsProvider` (`webdav-provider`):**
  - Synchronous, object-safe `VfsProvider` in `helm-vfs` supporting WebDAV (`PROPFIND`, `GET` with Range resume, `PUT`, `MKCOL`, `MOVE`, `DELETE`) over TLS-verified HTTPS (explicit opt-in for plain HTTP only), Basic/Bearer auth via OS keychain, and clean typed refusal on server-unsupported operations.
- **Unified Connection Manager & Connect Flow integration:**
  - Extend `ConnectionManager`, `connections.toml`, `connections.attempt.begin`, `locations.connect`, `helm-cli connections`, Desktop Connect to Server form, and TUI Connect dialog with `ftp`, `ftps`, and `webdav` protocols — reusing Helm's existing bounded cancellable connection attempts (`ADR-0114`), local-first reconnect-on-open (`ADR-0115`), and stable saved connection IDs (`ADR-0113`).
- **Embedded conformance test servers:** add deterministic local FTP/FTPS and WebDAV test fixtures in `helm-vfs` / `helm-testkit` running the shared provider conformance suite (`ADR-0015`).

## Capabilities

### New Capabilities

- `ftp-provider`: Synchronous `VfsProvider` for FTPS (explicit/implicit TLS) and opt-in plain FTP with passive transfers, MLSD/LIST parsing, keychain credentials, and conformance fixtures.
- `webdav-provider`: Synchronous `VfsProvider` for WebDAV over HTTPS/HTTP (`PROPFIND`, `GET`/`PUT`/`MKCOL`/`MOVE`/`DELETE`) with keychain credentials and conformance fixtures.

### Modified Capabilities

- `connection-manager`: persist and validate `ftp`/`ftps` (TLS mode) and `webdav` (base path/scheme) saved connection records without storing passwords in `connections.toml`.
- `remote-connect`: accept `ftp`/`ftps`/`webdav` protocol connect parameters, enforce TLS verification without silent downgrade, and integrate with bounded connection attempts and reconnect.
- `desktop-connections`: surface FTP/FTPS and WebDAV protocol options in the unified address-first Connect to Server form.
- `frontend-api`: additive `RemoteProtocol::Ftp`, `RemoteProtocol::Ftps`, `RemoteProtocol::WebDav` and protocol-specific non-secret connection options guarded by the schema snapshot.

## Impact

- `crates/helm-vfs`: `FtpProvider`, `WebDavProvider`, embedded test fixtures, and new evaluated Rust dependencies (must be justified against `docs/tech-stack.md` and recorded in an ADR before adding crates).
- `crates/helm-core` & `crates/helm-api`: protocol enums, attempt/connect/save args, keychain service keys (`helm.ftp`, `helm.webdav`), snapshots.
- `apps/helm-cli`, `apps/helm-desktop`, `apps/helm-tui`: CLI protocol flags and Desktop/TUI connect forms.
- Docs: update `docs/user-guide.md`, `docs/tc-migration.md`, and `docs/roadmap.md` (R12).

## Decision record

[ADR-0194](../../../../docs/adr/0194-isolate-ftp-and-webdav-transports.md) records the FTP and WebDAV transport choices, TLS policy and XML parsing limits.
