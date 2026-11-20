## 1. helm-vfs

- [x] 1.1 Fixture accepts a generated public key; test agent serves it. Failing tests for key-file, encrypted key, wrong passphrase and agent connects.
- [x] 1.2 `SftpAuth`, key and agent authentication, `sftp_key_needs_passphrase`; tests pass.

## 2. helm-core and helm-api

- [x] 2.1 `auth` / `key_file` on attempt begin and `locations.connect`; passphrase resolution with the host checked first; coalescing key. Tests against the fixture.
- [x] 2.2 Saved record stores method and key path, never a passphrase; save/create/update args and `ConnectionInfo`; snapshots.

## 3. Frontends

- [x] 3.1 `helm-cli` flags and product-loop tests (key file and agent).
- [x] 3.2 Desktop connect form method choice; TUI connect dialog.

## 4. Finish

- [x] 4.1 UX report NW10 / 3.2, user docs.
- [x] 4.2 Narrow tests, clippy, archive, ADR judgment.
