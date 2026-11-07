## ADDED Requirements

### Requirement: Dynamic target resolution is a bounded typed query
The API SHALL expose a resolve query for a saved favorite ID or an unsaved draft target, with the captured folder context and an explicit flag allowing file-system resolution. The result SHALL carry:
- the canonical template;
- the resolution class (no-I/O or file-system);
- either the resolved typed destination with its display form, or a typed error;
- resolution facts: the local date used, the variable and known-folder names used, the chosen newest child and skipped-entry count, and the repository root;
- the store revision and a request generation.

Typed errors SHALL cover invalid template, undefined variable, empty variable, unavailable known folder, invalid resolved path, no match, too many entries, no repository, unsupported location, no current folder, local-only token, needs resolution, cancelled, and missing folder with its creation plan. Draft results SHALL also report the canonical form after native-input conversion and any variables that are undefined on this machine. A superseded request SHALL be reported as cancelled and SHALL never be merged into a newer result. The query SHALL require a live workspace and SHALL return typed `NoWorkspace` otherwise. Folder search and favorites paging observations SHALL carry dynamic records as their template and class without any resolved path.

#### Scenario: Draft preview reports canonical form
- **WHEN** a frontend resolves the draft `%APPDATA%\Helm\{yyyy}` on Windows with default conversion
- **THEN** the result carries `{env:APPDATA}\Helm\{yyyy}`, the no-I/O class and the resolved path, and the store is unchanged

#### Scenario: File-system class without permission is not resolved
- **WHEN** a `{repo}` favorite is resolved without the file-system flag
- **THEN** the result is needs-resolution with the template and no provider call occurs

#### Scenario: Stale resolve reply is discarded
- **WHEN** a second resolve request supersedes a pending one
- **THEN** the first reports cancelled with its generation and cannot replace the second's result

### Requirement: Dynamic activation and folder creation cross the wire as typed outcomes
Favorite activation arguments SHALL accept an optional expected resolved destination. Activation outcomes SHALL distinguish opened (with template and resolved destination), resolution changed (with the new resolution), each typed resolution error, and missing folder (with nearest existing ancestor, ordered missing segments and creatability). The create-missing-folder command SHALL carry the favorite ID, the expected resolved destination, the captured target and a confirmation flag. Its outcomes SHALL distinguish confirmation required, each created segment with its operation identity, a chain failure with the segments that exist, a stale capture, and opened. The wire changes SHALL follow the repository's API versioning narrative and SHALL update schema snapshots, generated desktop types, CLI grammar and output, and exhaustive TUI consumers together. Public values SHALL contain no environment values beyond the resolved path.

#### Scenario: Snapshot guards the new shapes
- **WHEN** the API schema snapshot test runs after the change
- **THEN** it includes the resolve query, the dynamic target variants, the expected-destination argument and the create-missing-folder outcomes under the bumped API version

#### Scenario: Missing folder carries a creation plan
- **WHEN** activation of a date template finds two missing trailing segments
- **THEN** the outcome lists the nearest existing ancestor, the two segments in order and creatable true, and nothing was created


#### Scenario: Filesystem alias references preserve the existing query protocol
- **WHEN** filesystem alias preview and commit carry DynamicResolutionRef with an intent and generation
- **THEN** the existing explicit favorite query remains the resolution producer, the alias and destination/completion carriers default the optional reference absent, and the bounded retained owner supplies the original capture and permission
- **AND** old literal/no-I/O payloads retain their meaning and missing or unrelated references never authorize provider work

#### Scenario: Group preparation has public cancellation and progress ownership
- **WHEN** a dynamic group activation is prepared with a caller-supplied intent and generation
- **THEN** GroupOpenStatus observes that exact pending or retained terminal invocation without filesystem work, and folders.cancel addresses it while off-lock preparation is running
- **AND** a cancelled completion cannot install group effects or release physical admission before it returns, and a dynamic group without a public invocation identity is refused before work
