## ADDED Requirements

### Requirement: Properties routes to the system dialog when it can
Helm SHALL open the operating system's Properties dialog for the chosen set when
**every** entry in that set has an OS-accessible path and the platform route is
available. When any entry has no OS path, or the route is unavailable or fails,
Helm SHALL fall back to its own bounded Properties dialog and SHALL say why the
system dialog was not used. The route decision SHALL be made from the same
core-owned selection-or-cursor snapshot the other file handoffs use, so that one
definition of "the chosen set" governs every file tool. Helm MUST NOT split a
single request across both dialogs, and MUST NOT silently drop entries to make
the system route apply.

#### Scenario: Local files open the system dialog
- **WHEN** Properties is invoked on a chosen set whose entries all have OS paths,
  on a system where the route is available
- **THEN** the operating system's own dialog is requested for exactly those
  files, and Helm's own dialog is not shown

#### Scenario: A set without OS paths falls back with a reason
- **WHEN** Properties is invoked on a chosen set containing an archive member or
  a remote entry with no OS path
- **THEN** Helm's own bounded dialog opens for the whole set and states that the
  system dialog was unavailable for these files

#### Scenario: A mixed set is not split
- **WHEN** Properties is invoked on a set where some entries have OS paths and
  some do not
- **THEN** exactly one dialog opens — Helm's own — covering the whole set, and no
  entry is dropped to make the system route apply

#### Scenario: A failed system route still answers the question
- **WHEN** the system dialog route is attempted and fails or times out
- **THEN** Helm's own dialog opens for the same captured set and the failure is
  reported, rather than the command ending in an error with nothing shown

### Requirement: The route decision is exercisable without a desktop
The route decision SHALL be inspectable from the CLI: for a given chosen set, a
headless caller SHALL be able to learn which route Helm would take and why,
without a desktop session and without opening any dialog.

#### Scenario: CLI reports the route and its reason
- **WHEN** a headless caller asks which Properties route a chosen set would take
- **THEN** the answer names the route and, when it is the fallback, the reason —
  and no dialog is opened by asking
