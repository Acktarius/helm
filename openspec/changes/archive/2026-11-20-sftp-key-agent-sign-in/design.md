## Context

`SftpConnectOptions` held one `password`. Core resolves it (explicit, then credential store, then a typed "credentials required" after the host check) inside the attempt worker and holds the secret in memory for a consented keychain write.

## Decisions

1. **One method per connect, chosen by the caller.** `SftpAuth::{Password, KeyFile { path, passphrase }, Agent}` in `helm-vfs`; `auth` = `password | key | agent` on the wire. Helm does not try methods in turn the way `ssh` does: a file manager that silently falls back to another identity is harder to reason about than one that does what the form says. Default is `password`, so every existing caller is unchanged.
2. **One secret field.** The existing `password` argument carries the key passphrase when `auth` is `key`. One secret-bearing field keeps one redaction point, one held-secret path and one consent flag (`store_secret` / `store_password`). A method that needs two secrets at once (key plus password) is not supported; add a second field when that is asked for.
3. **Passphrase storage.** Stored under the existing `helm.sftp` service with account `key:<path>`. The passphrase belongs to the key, not to a host, so two servers using one key share one entry. A password account is always `user@host:port`, so the two do not collide in practice.
4. **Host first.** Password and key paths both run `verify_sftp_host` before reporting `CredentialsRequired`. Whether a key needs a passphrase is decided locally (`sftp_key_needs_passphrase`) so an unencrypted key never prompts. Agent sign-in needs no secret; the SSH handshake checks the host key before the agent is asked to sign.
5. **Wrong passphrase is `AuthenticationFailed`,** the same typed failure as a wrong password, so every frontend's existing "try again" path applies. A missing or unreadable key file is `InvalidInput` naming the path.
6. **Agent endpoint comes from the environment.** `SSH_AUTH_SOCK` (a Unix socket, or a named pipe on Windows); on Windows without it, the OpenSSH agent pipe, then Pageant. Machine-local, so it is an environment variable and not a saved field (AGENTS.md configuration rule). `SftpAuth::Agent { socket }` lets tests name the endpoint without touching process environment.
7. **Saved record.** `auth = "key"` + `key_file = "…"` or `auth = "agent"` in `connections.toml`; absent means password. No schema version bump: the keys are optional and older builds reject unknown keys loudly rather than dropping them. The key path is machine-local and is not exported by favorites interchange.
8. **Attempt coalescing.** The method and key path join the non-secret auth context, so a password begin never shares a worker with a key or agent begin.

## Not done

- Agent certificates and `IdentitiesOnly`-style key selection: the agent's plain public keys are tried in order.
- `~/.ssh/config` (`IdentityFile`, `IdentityAgent`).
- Key plus password on one connect.

## Risks

- An agent holding many keys can hit a server's `MaxAuthTries`. Accepted for now; key selection is the follow-up.
