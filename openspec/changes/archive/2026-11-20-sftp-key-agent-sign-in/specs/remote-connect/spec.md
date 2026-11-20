## ADDED Requirements

### Requirement: Connect carries one sign-in method
`connections.attempt.begin` and `locations.connect` SHALL accept `auth` (`password`, `key` or `agent`; default `password`) and `key_file`. `auth = key` without `key_file` MUST be refused before any network work. With `auth = key` the secret argument is the key's passphrase, resolved in this order: an explicit value, the credential store entry for that key file, no passphrase. When the key is encrypted and no passphrase is available, Helm SHALL first verify that the host answers and its key is trusted, and only then report that credentials are required. `auth = agent` SHALL never read or ask for a secret. Begins that differ in method or key file MUST NOT share one worker.

#### Scenario: Key file connect through the product entry point
- **WHEN** `helm-cli` connects with `auth = key` and an accepted key file
- **THEN** the SFTP location is listed and its folder can be read

#### Scenario: Agent connect through the product entry point
- **WHEN** `helm-cli` connects with `auth = agent` while an agent holding an accepted key is reachable
- **THEN** the SFTP location is listed and its folder can be read

#### Scenario: Wrong host is reported before the passphrase is asked for
- **WHEN** connect names an encrypted key with no passphrase and the host does not answer
- **THEN** the failure is the connect failure, not a credentials-required prompt

#### Scenario: Passphrase is stored only on consent
- **WHEN** a key connect succeeds with an explicit passphrase and storage consent
- **THEN** the credential store holds the passphrase for that key file and no Helm-owned file contains it
