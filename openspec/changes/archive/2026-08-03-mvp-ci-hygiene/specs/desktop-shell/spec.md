## ADDED Requirements

### Requirement: Cursor/selection refresh classification lives outside the key module

The desktop shell's post-execute classifier that decides whether a command is
cursor- or selection-only (so the shell can refresh the active panel window
without a full Workspace snapshot reload) SHALL live outside the key-forwarding
module. The key-forwarding module MUST remain free of command-id namespace
string literals used as keymap or command-binding data. Classifying an
already-executed command id by namespace prefix for refresh policy is shell
orchestration, not key-to-command mapping.

#### Scenario: Classifier is not under the keys module

- **WHEN** the desktop frontend source tree is inspected for
  `isCursorOrSelectionOnly` (or equivalent)
- **THEN** that helper is not defined under the key-forwarding directory
  (`frontend/src/keys/`)

#### Scenario: Key-layer purity guard stays green

- **WHEN** the frontend unit suite runs, including the key-layer
  "contains no command ids" guard
- **THEN** the guard passes without excluding files by special-case name
  and without relaxing the forbidden namespace list
