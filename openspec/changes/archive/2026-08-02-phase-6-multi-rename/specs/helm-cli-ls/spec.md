## ADDED Requirements

### Requirement: multi-rename drives batch rename headless
`helm-cli` SHALL expose a `multi-rename` subcommand that applies multi-rename
rules to the given paths (or workspace selection) through the same
`file.multi_rename.apply` / Engine MultiRename stack used by commands, waits
for clean completion, and exits non-zero on failure. The CLI (or workspace
`exec file.multi_rename.undo`) MUST also be able to undo the last successful
apply as one reverse job so the product loop can assert restored names.

#### Scenario: CLI multi-rename renames files
- **WHEN** `helm-cli multi-rename` runs with valid rules over two existing files
- **THEN** the command exits zero and both files exist under the new basenames

#### Scenario: Undo restores originals via the stack
- **WHEN** after a successful CLI/workspace multi-rename apply, undo is
  invoked through the registered undo command
- **THEN** the files exist under their original basenames
