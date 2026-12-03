## ADDED Requirements

### Requirement: The v1 settings carry an optional elevated-retry offer switch
The versioned settings store SHALL carry an optional `safety.offer_elevated_retry` boolean that defaults to `true` when absent. It SHALL be added additively within schema version 1 with no migration. Load/save, typed settings query/update and `helm-cli settings` SHALL round-trip it, and the checked settings example SHALL document it. When it is `false`, every failure SHALL report elevation `Ineligible` with reason `DisabledBySetting` and elevated-retry commands SHALL be refused with that reason. A rejected write MUST leave the prior stored value unchanged.

#### Scenario: Legacy file defaults to offering
- **WHEN** a v1 settings file without `safety.offer_elevated_retry` is loaded
- **THEN** the store reports `offer_elevated_retry = true` and does not fail

#### Scenario: Disabling hides the offer and refuses the command
- **WHEN** `safety.offer_elevated_retry` is set to `false` through `helm-cli settings` and an access-denied failure is queried and retried with administrator rights
- **THEN** the failure reports `DisabledBySetting` and the retry command is refused without starting a helper
