## MODIFIED Requirements

### Requirement: Saved connections persist non-secret fields
Helm SHALL persist saved remote connections as structured TOML containing
stable opaque id, nickname, kind, host, optional port, optional username, optional remote_root,
optional share, and optional auto_reconnect. Kind SHALL be `sftp` or `smb`.
SMB entries MUST include share and MUST NOT require username or port. New writes SHALL carry a schema version; legacy records SHALL remain readable through migration. The store
MUST NOT contain passwords or other secrets. Default path SHALL be under the
platform data directory (`connections.toml`); loaders MUST accept an injectable
path for tests.

#### Scenario: Round-trip save and list
- **WHEN** a connection is saved with nickname, sftp kind, host, port, username,
  and auto_reconnect
- **THEN** a subsequent list returns the same non-secret fields and the on-disk
  TOML contains no password field

#### Scenario: SMB round-trip save and list
- **WHEN** a connection is saved with nickname, smb kind, host, share, and
  auto_reconnect
- **THEN** a subsequent list returns those fields, the TOML kind is `smb`, and
  the file contains no password field

#### Scenario: Missing store is empty
- **WHEN** the connections file is absent
- **THEN** list returns an empty set and no error

#### Scenario: Malformed store fails loud
- **WHEN** the connections file is not valid TOML for the schema
- **THEN** load returns a typed error and does not silently ignore the file

### Requirement: Nickname uniquely identifies a saved connection
Stable opaque record IDs SHALL be the mutation identity. Nicknames SHALL remain unique within the store for legacy lookup. Legacy save with an existing nickname SHALL replace that entry's non-secret values (upsert) while retaining its ID. New create/update-by-ID commands SHALL reject nickname collisions; rename SHALL atomically change only the selected record's label. Delete by unknown nickname SHALL return a
typed not-found error. Supported kinds MUST be `sftp` and `smb`; unknown kinds
MUST fail at load or save.

#### Scenario: Upsert by nickname
- **WHEN** save is called twice with the same nickname and different host
- **THEN** list shows a single entry with the latest host

#### Scenario: Delete removes entry
- **WHEN** delete runs for an existing nickname
- **THEN** list no longer includes that nickname

#### Scenario: Unknown kind rejected
- **WHEN** a store entry or save request uses a kind other than `sftp` or `smb`
- **THEN** the operation fails with a typed error

## ADDED Requirements

### Requirement: Saved record migration rename and forgetting preserve independent state
Legacy saved records SHALL migrate atomically to stable IDs preserving names, SMB/SFTP endpoint fields, startup flags and credential account keys. The first successful conversion SHALL retain a backup; malformed/unknown schemas or duplicate IDs SHALL fail visibly without overwriting. Rename SHALL retain ID/mount/keychain identity. Forget SHALL remove only the addressed record and startup preference, retaining credentials and live mounts. Example schemas and downgrade limits SHALL be documented beside the loader.

#### Scenario: Rename then restart
- **WHEN** a migrated SMB record is renamed and reloaded
- **THEN** its ID, endpoint/startup choice and active mount identity remain unchanged

#### Scenario: Aliases
- **WHEN** two differently named records point to the same endpoint
- **THEN** forgetting one keeps the other and the mount

#### Scenario: Migration write fails
- **WHEN** storage fails before atomic replacement
- **THEN** the original legacy records remain recoverable and no partial store is installed
