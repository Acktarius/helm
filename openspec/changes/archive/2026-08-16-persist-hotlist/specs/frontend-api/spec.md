## MODIFIED Requirements

### Requirement: Errors are representable on the wire
`helm-api` SHALL define a serde- and schema-derived `ApiError` conveying what failed, which path or target it concerned, why it failed, and what the user can do next. Core error types MUST be convertible into it, so no failure reaches a frontend as an opaque string. Hotlist store syntax, unsupported-version, and I/O/no-store failures SHALL have distinct error kinds so a shell can explain whether the file must be fixed, upgraded, or made writable.

#### Scenario: Core error converts to a wire error
- **WHEN** a command fails with a typed core error
- **THEN** the consumer receives an `ApiError` carrying the failing target and an actionable reason

#### Scenario: Error survives serialization
- **WHEN** an `ApiError` is serialized and deserialized
- **THEN** the round-tripped value is equal to the original

#### Scenario: Hotlist store failures stay distinct
- **WHEN** hotlist loading or saving fails because of syntax, unsupported version, or I/O/no attached store
- **THEN** the consumer receives the matching dedicated error kind with an actionable recovery hint
