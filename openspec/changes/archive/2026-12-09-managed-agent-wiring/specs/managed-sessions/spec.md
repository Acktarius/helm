## MODIFIED Requirements

### Requirement: Sessions get their own folder and environment

`helm-cli managed env` SHALL create a session folder with a lease in an allocate root before returning, and SHALL print `TMP`, `TEMP`, `TMPDIR`, `HELM_SESSION_DIR` and the active profiles' variables quoted for the requested shell, or as JSON. Concurrent sessions SHALL receive distinct folders. When the environment already names a session (`HELM_SESSION_ID` and `HELM_SESSION_DIR`) whose lease exists, matches the id and has no end time, `managed env` SHALL return that session's folder and variables, re-expanded for the requested repository, and SHALL NOT create a new folder.

#### Scenario: Two agents at once

- **WHEN** two agents run `managed env` at the same time
- **THEN** each receives a different, existing session folder

#### Scenario: Path with spaces

- **WHEN** the root path contains spaces and quotes
- **THEN** the printed assignments set the exact path in every shell that can represent the value

#### Scenario: Value cannot be exported to cmd

- **WHEN** cmd output is requested and an environment value contains a double quote, percent sign or newline
- **THEN** the command refuses the value with an error naming the variable and suggesting `--shell json` or `--shell pwsh`

#### Scenario: Nested shell reuses the session

- **WHEN** a shell that already received a session starts a child shell whose profile hook runs `managed env` again
- **THEN** the child receives the same `HELM_SESSION_DIR` and no new session folder is created

#### Scenario: Closed inherited session

- **WHEN** the inherited session's lease has an end time
- **THEN** `managed env` creates a new session

### Requirement: Reversible shell-hook setup for external shells and agents

`helm-cli managed shell-hook print|install|remove` SHALL preview, install, or cleanly remove a clearly delimited marker block in the user's chosen shell profile (Windows PowerShell, PowerShell 7, Bash, Zsh, Fish) so external terminals apply the managed tool environment. The block SHALL call `helm-cli` by the absolute path resolved at install time and fall back to `helm-cli` on PATH. On Windows the PowerShell profile paths SHALL be derived from the Documents known folder. `install` SHALL require explicit user confirmation (never run silently), SHALL support `--dry-run`, and `remove` SHALL restore the profile without touching user lines outside the Helm marker block. Tools whose outputs have no global environment variable (such as Jest coverage or repo-local Vitest caches) SHALL be explicitly listed as handled via scan/adopt or project rules rather than hidden config edits.

#### Scenario: Preview and uninstall shell hook cleanly

- **WHEN** the user runs `managed shell-hook install --shell pwsh --dry-run` followed by `install` and `remove`
- **THEN** `--dry-run` prints the exact marker block without writing, `install` appends only the delimited block, and `remove` deletes only that block leaving the rest of the profile byte-identical

#### Scenario: Windows PowerShell profile

- **WHEN** the user runs `managed shell-hook install --shell powershell` on Windows with Documents redirected to OneDrive
- **THEN** the block is written to `WindowsPowerShell\Microsoft.PowerShell_profile.ps1` under the redirected Documents folder and calls the absolute `helm-cli` path
