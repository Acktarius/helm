## ADDED Requirements

### Requirement: Saved connections remember the sign-in method
A saved SFTP connection SHALL record its sign-in method and, for a key, the key file path. A record with neither is a password record, so existing stores read unchanged. A passphrase MUST NOT appear in the store. Connecting a saved record SHALL use its recorded method. The key file path is machine-local and MUST NOT be written to a favorites export.

#### Scenario: Saved key connection reconnects
- **WHEN** a record saved with `auth = key` and a key file is connected by nickname
- **THEN** it signs in with that key and asks for no password

#### Scenario: Old store reads as password
- **WHEN** a store written before this change is listed
- **THEN** every SFTP record reports the password method
