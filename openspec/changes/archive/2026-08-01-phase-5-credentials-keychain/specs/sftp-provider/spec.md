## ADDED Requirements

### Requirement: Host-key verify distinguishes unknown and mismatch
`SftpProvider` / the shared SFTP connection handle SHALL verify the server host
key against the configured OpenSSH-format known_hosts path (defaulting to the
user known_hosts when unset). An unknown key MUST surface a typed untrusted
error that includes a fingerprint suitable for display. A changed key (same
host/port, different key material) MUST surface a distinct typed mismatch error
that includes a fingerprint. When `insecure_accept_any_host_key` is true
(fixture only), verification MAY be skipped.

#### Scenario: Unknown key is untrusted with fingerprint
- **WHEN** connect verifies against an empty or non-matching known_hosts file
  and accept-new is not set
- **THEN** the call fails with `HostKeyUntrusted` (or equivalent) carrying host,
  port, and fingerprint

#### Scenario: Changed key is mismatch with fingerprint
- **WHEN** known_hosts already records a key for host:port and the server
  presents a different key
- **THEN** the call fails with `HostKeyMismatch` (or equivalent) carrying host,
  port, and fingerprint

#### Scenario: Matching known_hosts allows connect
- **WHEN** known_hosts contains the server’s current key for host:port
- **THEN** host-key verification succeeds and authentication proceeds

### Requirement: Accept-new learns unknown host keys
The provider SHALL append an unknown server host key to the configured
known_hosts path (creating the file if needed) via the OpenSSH-compatible
learn path when connect options set `accept_new_host_key`, then accept the
key for that connection. Passwords in connect options MUST remain redacted in
`Debug` output.

#### Scenario: Learn then reconnect without accept-new
- **WHEN** a first connect with `accept_new_host_key` records the key and a
  second connect uses the same known_hosts path without `accept_new_host_key`
- **THEN** the second connect’s host-key verification succeeds
