# managed-project-rules Specification

## Purpose
TBD - created by archiving change managed-exec-and-project-rules. Update Purpose after archive.

## Requirements

### Requirement: Projects can only add protection

A project's `.helm/managed.toml` SHALL be able to label folders inside the project with a kind, recommend profiles, lengthen retention and add `never_touch` patterns. It SHALL NOT enroll roots, shorten retention, authorise any action, set environment variables or name programs. Any disallowed or unknown key SHALL reject the whole file with diagnostics.

#### Scenario: Shorter retention requested

- **WHEN** a project file sets a retention shorter than the user's
- **THEN** the file is rejected and the user's retention applies

#### Scenario: Never touch

- **WHEN** a project marks `fixtures/golden` as `never_touch`
- **THEN** plans block that folder with a project-rule reason

### Requirement: Project rules are confined

Project rules SHALL use the `project-places` discovery and confinement: nearest file, bounded size, repo-relative literal paths without `..`, absolute paths or links. Rules SHALL apply only to folders inside configured roots, and the report SHALL name the project file for each rule it contributed.

#### Scenario: Path outside the project

- **WHEN** a project file labels `../other`
- **THEN** the file is rejected and nothing outside the project is affected
