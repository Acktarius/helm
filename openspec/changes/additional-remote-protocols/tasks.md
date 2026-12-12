## 1. Dependency evaluation and VFS providers (`helm-vfs`)

- [x] 1.1 Evaluate pure-Rust/rustls FTP and WebDAV client crates against `docs/tech-stack.md` and record an ADR on protocol crate choices and TLS/XML security boundaries.
- [x] 1.2 Implement `FtpProvider` (explicit/implicit FTPS + opt-in FTP, passive mode, MLSD/LIST, offset resume, staged write, no TLS downgrade) plus embedded loopback FTPS/FTP fixture passing the provider conformance suite; verify `cargo test -p helm-vfs ftp`.
- [x] 1.3 Implement `WebDavProvider` (HTTPS + opt-in HTTP, bounded XXE-safe XML `PROPFIND`, `Range` reads, `PUT`/`MKCOL`/`MOVE`/`DELETE`) plus embedded loopback WebDAV fixture passing the provider conformance suite; verify `cargo test -p helm-vfs webdav`.

## 2. Core Connection Manager, attempts, and API

- [x] 2.1 Wire `ftp`, `ftps`, and `webdav` into `helm-core` `ConnectionManager`, keychain services (`helm.ftp`, `helm.webdav`), `connections.attempt.begin`, `locations.connect`, and reconnect-on-open; update `helm-api` and snapshots; verify `cargo test -p helm-api` and `cargo test -p helm-core`.

## 3. CLI, Desktop, TUI, and docs

- [x] 3.1 Add `helm-cli` FTPS/FTP and WebDAV connect/save flags and headless product-loop tests against embedded fixtures in `cargo test -p helm-cli`.
- [x] 3.2 Regenerate desktop API types and extend Desktop Connect to Server and remote pane chrome (including unencrypted warnings for plain FTP/HTTP); verify Vitest tests, contrast gate, and `vite build`.
- [x] 3.3 Extend TUI Connect dialog for FTPS/FTP and WebDAV; verify `cargo test -p helm-tui`.
- [ ] 3.4 Update `docs/user-guide.md`, `docs/tc-migration.md`, and `docs/roadmap.md` (R12); verify workspace clippy, `cargo fmt --check`, and non-soak workspace tests pass.

## Product loop

The headless CLI test `workspace_network_connections::additional_remote_protocols_mount_list_and_store_only_with_consent` passed on Windows. It opened the embedded FTP and HTTP WebDAV locations, checked the mounted pane entries and verified credential storage consent. Provider conformance tests covered the same file operations over explicit FTPS, implicit FTPS and HTTPS with fixture certificates. No public server or system trust-store changes were needed.
