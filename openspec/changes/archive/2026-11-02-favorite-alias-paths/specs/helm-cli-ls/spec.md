## ADDED Requirements

### Requirement: CLI path arguments accept favorite aliases
The file and folder path arguments of `helm-cli` one-shot subcommands SHALL resolve an argument whose first character is `@` through the shared alias-path grammar. These are the path arguments of `ls`, `sort`, `filter`, `watch`, `find --root`, `view`, `edit`, `terminal`, `copy`, `move`, `multi-rename` and `workspace --root`. The favorites store SHALL be located by the same policy the desktop and TUI use: an explicit `--hotlist-store` where the subcommand has one, otherwise `HELM_HOTLIST_FILE`, otherwise `data_dir()/hotlist.toml`. It SHALL be read at most once per process, and only when at least one argument begins with `@`. That read SHALL NOT migrate, lock for mutation or write the store. A versionless or v1 store SHALL produce a typed alias-unavailable error that explains that the store has not been migrated. A resolved local alias SHALL behave exactly as if the resolved absolute path had been passed. A remote alias SHALL fail with a typed local-only error that names the alias and points to `helm-cli workspace`, and SHALL NOT connect. Unknown, unavailable and invalid aliases SHALL exit non-zero with the typed message, suggestions and `./@name` hint. An argument that does not begin with `@` SHALL behave as before. Store, settings, session, connections, queue, fixture and known-hosts path options SHALL NOT accept aliases. In `helm-cli workspace`, directives that take entry text SHALL accept alias paths through pick-only resolution and folder open. The typed `navigate <JSON VPathRepr>` directive SHALL remain a typed path.

#### Scenario: Alias argument equals the resolved path
- **WHEN** `helm-cli ls @proj/src` runs against a store whose `proj` alias targets a local fixture folder
- **THEN** its output and exit status are identical to `helm-cli ls` given that folder's resolved absolute `src` path

#### Scenario: Literal @ name through the escape
- **WHEN** `helm-cli ls ./@types` runs in a folder that contains `@types`
- **THEN** it lists that folder, and the favorites store is not read

#### Scenario: Plain arguments never touch the store
- **WHEN** `HELM_HOTLIST_FILE` points at a malformed file and `helm-cli ls` receives an absolute path
- **THEN** the listing succeeds, and the store file is not opened

#### Scenario: Remote alias is refused locally
- **WHEN** `helm-cli ls @server/logs` names a remote favorite
- **THEN** the command exits non-zero with the typed local-only error, and no connection attempt starts

#### Scenario: Workspace directive resolves without connecting
- **WHEN** a `helm-cli workspace` script resolves `@server/logs` in pick-only mode and then queries both panes
- **THEN** the printed resolution is the saved-connection reference with `logs` appended, the panes are unchanged, and the connection-attempt query is empty
