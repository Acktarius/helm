## Why

Helm signs in to SFTP with a password only. Most servers that administrators care about accept keys, and many refuse passwords outright, so Helm cannot connect to them at all (UX review 2026-11-19, NW10 and section 3.2). The first half of NW10, checking the host before asking for a password, landed in 7af59956. This change adds the missing sign-in methods.

## What Changes

- `helm-vfs` signs in with a private key file (optional passphrase) or through the running SSH agent, next to the password.
- A connect carries one sign-in method: `password` (default, unchanged), `key` or `agent`. `connections.attempt.begin`, `locations.connect` and the saved-connection commands accept `auth` and `key_file`.
- A saved connection remembers its method and key file path. A passphrase is never written to `connections.toml`; it lives only in the credential store, and only on explicit consent.
- The host is reached and its key checked before a passphrase is asked for, the same order the password path already keeps.
- `helm-cli` gains `--sftp-auth` / `--sftp-key-file` (workspace defaults) and `--auth` / `--key-file` on `connections save`. The desktop connect form and the TUI connect dialog offer the choice Password / Key file / Agent.
- The embedded SFTP fixture accepts one generated public key and ships a test SSH agent.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `sftp-provider`: key-file and agent authentication.
- `remote-connect`: sign-in method on connect, passphrase resolution, host check before the passphrase.
- `connection-manager`: saved records carry the method and key file path, never a passphrase.
- `desktop-connections`: the connect form offers the sign-in method.

## Impact

- `helm-vfs`: `SftpConnectOptions.password` becomes `auth: SftpAuth`. New direct dependency on `futures` (already in the lock file through `russh`) for the fixture agent.
- `helm-core`: attempt args, attempt coalescing key, saved-connection store (new optional `auth` / `key_file` TOML keys; old files read unchanged).
- `helm-api`: `SftpAuthMethod`; `ConnectionInfo` gains `auth` and `key_file`. Additive; snapshots updated.
- Frontends: `helm-cli`, `helm-desktop`, `helm-tui`.
- Docs: UX report NW10 / 3.2, user docs where the CLI flags are listed.

## Decision record

- [ADR-0148](../../../../docs/adr/0148-sftp-signs-in-with-one-chosen-method.md): SFTP signs in with one chosen method: password, key file or agent.
