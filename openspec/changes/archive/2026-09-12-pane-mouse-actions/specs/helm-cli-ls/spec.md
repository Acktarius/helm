## ADDED Requirements

### Requirement: CLI captures drop destinations for scripted transfers

`helm-cli workspace` SHALL let a script capture a transfer destination for a pane in one directive.

- **Pane only:** the captured destination identifies the pane's current directory.
- **Pane plus row:** naming a row in the pane's currently loaded listing window also yields that row's listing source identity and row identity (index, generation and entry token).
- **Use:** that shape SHALL be accepted unchanged as the `destination` of `file.copy` / `file.move` and of `ImportFiles`.
- **Unknown row:** a name that is not in the currently loaded listing window SHALL be reported as unresolved rather than silently capturing the pane directory.

#### Scenario: Script copies into a captured child directory
- **WHEN** a script captures the destination for child directory `child` in the right pane and runs `file.copy` with it
- **THEN** the chosen files land byte-identical inside `child`, and nothing is written to the right pane's directory

#### Scenario: Stale captured row does no work
- **WHEN** the captured child directory is replaced and the pane re-lists before the script submits the transfer
- **THEN** the command is refused and no file is written anywhere
