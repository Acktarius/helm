## ADDED Requirements

### Requirement: SFTP authenticates with a key file or the SSH agent
The SFTP provider SHALL authenticate with exactly the method its connect options name: a password, a private key file with an optional passphrase, or the running SSH agent. The server's host key MUST be checked before any of them is used. A wrong passphrase and a key or agent identity the server refuses SHALL both surface as the typed authentication failure; a key file that cannot be read SHALL surface as invalid input naming the path. Reconnect SHALL reuse the same method.

#### Scenario: Key file signs in
- **WHEN** connect names a key file whose public key the server accepts
- **THEN** the connection succeeds without any password

#### Scenario: Encrypted key needs its passphrase
- **WHEN** connect names an encrypted key file with a wrong passphrase
- **THEN** connect fails with the typed authentication failure

#### Scenario: Agent signs in
- **WHEN** connect names the agent and the agent holds a key the server accepts
- **THEN** the connection succeeds and the private key never leaves the agent

#### Scenario: Agent holds no accepted key
- **WHEN** connect names the agent and the server accepts none of its keys
- **THEN** connect fails with the typed authentication failure
