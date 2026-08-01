## ADDED Requirements

### Requirement: Connect resolves password from keychain
`locations.connect` SHALL resolve the SFTP password in this order: (1) a
non-empty password supplied in connect arguments (including values merged from
`helm-cli` flags/env for fixtures), (2) a lookup in the credential store for
account `username@host:port` under service `helm.sftp`, (3) a typed credential
missing failure. Helm MUST NOT read passwords from Helm-owned config files.

#### Scenario: Explicit password wins
- **WHEN** connect is invoked with an explicit password and a different password
  exists in the credential store for the same account
- **THEN** authentication uses the explicit password

#### Scenario: Keychain used when password omitted
- **WHEN** connect is invoked without an explicit password and the credential
  store holds a password for that account
- **THEN** authentication uses the stored password and the connection succeeds
  against a reachable endpoint

#### Scenario: Missing password fails typed
- **WHEN** connect is invoked without an explicit password and the credential
  store has no entry for that account
- **THEN** connect fails with a typed credential-missing error without hanging

### Requirement: Optional store password after successful connect
Helm SHALL write the password used for a successful authentication into the
credential store when connect arguments request `store_password` (or the
equivalent CLI/env flag). A failed connect MUST NOT store the password.

#### Scenario: Store on success
- **WHEN** connect succeeds with `store_password` set and an explicit password
- **THEN** a later connect without an explicit password retrieves that password
  from the credential store

#### Scenario: No store on auth failure
- **WHEN** connect fails authentication with `store_password` set
- **THEN** the credential store does not gain or overwrite an entry for that
  account from this attempt

### Requirement: Accept-new host key on connect
`locations.connect` SHALL support an `accept_new_host_key` flag (and matching
CLI/env). When set, an **unknown** server host key MUST be recorded into the
configured OpenSSH-format known_hosts file and the connection MAY proceed. A
**changed** host key MUST still be refused with a typed mismatch error.
`insecure_accept_any_host_key` remains fixture/e2e-only and MUST NOT be the
production default.

#### Scenario: Accept-new records unknown key
- **WHEN** connect runs with `accept_new_host_key` against a server whose key is
  absent from the known_hosts path
- **THEN** the fingerprint is recorded in that known_hosts file and connect
  succeeds (given valid credentials)

#### Scenario: Mismatch refused even with accept-new
- **WHEN** the known_hosts entry for host:port exists but the server presents a
  different key and `accept_new_host_key` is set
- **THEN** connect fails with a typed host-key mismatch error and does not
  overwrite the recorded key
