## ADDED Requirements

### Requirement: SMB assistance prepares an OS-owned mount handoff

Helm SHALL accept an explicit SMB host and share name and produce a bounded,
non-secret assistance plan containing the current OS, a canonical
`smb://host/share` URL, and an exact platform-specific command suitable for
copying. Helm MUST validate the host/share, encode the share as one URL segment,
and MUST NOT invoke a mount tool, request credentials, store credentials, or
claim the share mounted.

#### Scenario: Valid host and share produce one canonical plan
- **WHEN** assistance is requested for host `nas.local` and share `Team Files`
- **THEN** the plan contains `smb://nas.local/Team%20Files` and the current platform's exact copyable command

#### Scenario: Invalid endpoint is refused before launch
- **WHEN** the host or share is empty, contains controls, or would escape its URL component
- **THEN** Helm returns a typed validation error and invokes no opener or mount process

#### Scenario: Plan contains no credential channel
- **WHEN** an assistance plan crosses the API or CLI boundary
- **THEN** its schema contains only OS, URL, and command fields and no username, password, secret, or credential field

### Requirement: Headless SMB assistance uses the product planner

`helm-cli` SHALL expose a preview command using the same assistance planner as
the desktop. Preview SHALL be the default; an explicit `--open` flag SHALL hand
the validated URL to the system opener and SHALL report only successful launch,
not a successful mount.

#### Scenario: CLI preview is inert and stable
- **WHEN** the operator runs `helm-cli smb-assist nas.local Public`
- **THEN** stdout contains stable OS, URL, and command lines and no process is launched

#### Scenario: CLI open uses the validated URL
- **WHEN** the operator supplies `--open` for a valid plan
- **THEN** the system opener receives that plan's canonical URL as one argument and the CLI does not invoke a mount executable

