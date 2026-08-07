# credentials-keychain — delta for phase-7-iii-deferred-chrome

## ADDED Requirements

### Requirement: Credential existence is checkable without retrieving the secret
The credential store SHALL offer an existence check that reports whether a secret is
stored for a service/account pair without returning the secret itself. The fake
credential store SHALL implement the same check for tests.

#### Scenario: Existing credential reports present
- **WHEN** a secret was stored for an account and the existence check is called
- **THEN** it reports present and no secret material is returned or logged

#### Scenario: Missing credential reports absent without error noise
- **WHEN** no secret is stored for an account and the existence check is called
- **THEN** it reports absent as a normal result, not as an error

#### Scenario: Fake store parity
- **WHEN** tests use the fake credential store
- **THEN** the existence check behaves identically to set/get expectations without touching an OS keychain
