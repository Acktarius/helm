## ADDED Requirements

### Requirement: API exposes archive password, index, and format contracts
`helm-api` SHALL expose, additively and guarded by the API schema snapshot:
- `ApiErrorKind` variants `ArchivePasswordRequired { archive, scope, method }`, `ArchivePasswordRejected { archive }`, `ArchiveEncryptionUnsupported { method }`, `ArchiveIndexLimit { limit }`, and `ArchiveNeedsLocalFile { size, cap }`;
- registered commands `archive.unlock` (arguments `archive`, write-only `password`) and `archive.forget_passwords` (no arguments, palette-visible, no default key binding);
- a `Query::ArchiveIndexStatus { archive }` result of `Building { compressed_read, compressed_total, members }`, `Ready { members, udf_present }`, `Failed { kind }`, or `NotIndexed`;
- `file.pack` and `JobSubmission::Pack` arguments accepting optional `encryption { method: "aes256", encrypt_names }` and a write-only `password`;
- a parked-question variant `ArchivePassword { archive, method, attempt, purpose }` with answers `Retry`, `SkipEncrypted`, and `Cancel`, submitted through `Command::ResolveArchivePassword` with the job id and optional observed generation. A read retry follows `archive.unlock`. A creation retry accepts a write-only replacement password.

Write-only password fields SHALL deserialize but MUST NOT appear in any serialized response, event, or snapshot output. Generated desktop types SHALL stay aligned with the schema.

#### Scenario: Snapshot includes archive contracts and no password output
- **WHEN** `helm-api` schema snapshot tests run
- **THEN** the additive archive shapes match the committed snapshot and no response or event schema contains a password field

#### Scenario: Index status reports progress
- **WHEN** `ArchiveIndexStatus` is queried for a `.tar.zst` whose index build is in progress on a fixture with a paced parent
- **THEN** the result is `Building` with `compressed_read` not greater than `compressed_total`, and after the build it is `Ready` with the member count
