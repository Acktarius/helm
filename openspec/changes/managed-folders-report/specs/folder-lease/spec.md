## ADDED Requirements

### Requirement: Lease file is an open versioned format

A lease SHALL be a UTF-8 JSON file named `.helm-lease.json` in the folder it describes, at most 16 KiB, with a `schema` value of `helm.lease/v1`. The fields `schema`, `kind`, `producer` and `created` SHALL be required. A JSON Schema for the format SHALL be published with Helm's documentation.

#### Scenario: Minimal lease written by another tool

- **WHEN** a test runner without Helm writes a lease with only the required fields
- **THEN** Helm reports the folder with that kind and the kind's default retention

### Requirement: Unknown and invalid content fails safe

Helm SHALL ignore and preserve unknown fields. A newer schema version, duplicate keys, a mistyped field or an oversized file SHALL make the lease invalid, and the report SHALL show the reason.

#### Scenario: Newer version

- **WHEN** a lease declares `helm.lease/v2`
- **THEN** the folder is reported with an unsupported-version reason

#### Scenario: Unknown field preserved

- **WHEN** Helm rewrites a lease that contains an unknown field
- **THEN** the field is still present afterwards

### Requirement: A lease is bound to its location

A lease SHALL count only in a direct child of a managed root and only when its recorded path matches that location. Reading a lease SHALL NOT follow links.

#### Scenario: Copied folder

- **WHEN** a folder with a lease is copied to another location in the root
- **THEN** the copy is reported with a path-mismatch reason

### Requirement: Retention is clamped

A lease's `retainUntil` SHALL be clamped between the kind's default retention and the policy limit. A lease `pin` SHALL protect the folder and SHALL be shown as a producer pin in the report.

#### Scenario: Excessive retention

- **WHEN** a lease asks for a retention beyond the policy limit
- **THEN** the report shows the policy limit as the effective retention and says it was clamped
