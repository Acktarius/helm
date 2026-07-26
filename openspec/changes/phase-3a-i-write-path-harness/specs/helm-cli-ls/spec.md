## ADDED Requirements

### Requirement: CLI drives every write operation headless
`helm-cli` SHALL expose subcommands that create a file with given content, create a directory, delete a path in both modes, rename a path, and read a path back — so every write-side operation is exercisable end-to-end against a real filesystem without a UI, per P2.

Assertions SHALL check the **resulting filesystem state**, not that a command printed something: after a write, the file exists with exactly the expected bytes; after a delete, the path is gone.

#### Scenario: Write then read back through the CLI
- **WHEN** the CLI writes content to a path and then reads that path
- **THEN** the output is exactly the content written, and the file exists on disk

#### Scenario: Recursive delete removes a tree
- **WHEN** the CLI deletes a populated directory in recursive mode
- **THEN** the directory and its contents no longer exist

#### Scenario: Non-recursive delete of a populated directory is refused
- **WHEN** the CLI deletes a populated directory without recursion
- **THEN** it exits non-zero with an actionable message and the directory is intact

#### Scenario: Rename moves the entry
- **WHEN** the CLI renames a path
- **THEN** the old path no longer exists and the new path holds the original content

### Requirement: Write failures surface actionably
A failed write-side operation SHALL exit non-zero and report what failed, on which path, why, and what the user can do — the same standard the workspace commands already meet.

#### Scenario: Writing into a missing parent fails clearly
- **WHEN** the CLI writes to a path whose parent directory does not exist
- **THEN** it exits non-zero and names the missing parent
