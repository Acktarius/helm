## ADDED Requirements

### Requirement: Aliases are addressable path tokens
A new or edited alias SHALL be 1 to 64 UTF-8 bytes long. It SHALL NOT contain `/`, `\`, Unicode whitespace or control characters. It SHALL NOT begin with `@`, and it SHALL NOT be `.` or `..`. A violation SHALL produce a typed alias field error and leave the durable and live collection unchanged. Alias uniqueness and alias-path resolution SHALL use the same Unicode lowercase comparison key, so no two favorites can claim one alias path. An alias saved before this rule that violates it SHALL still load, SHALL stay unique and searchable, and SHALL be reported in observations as not usable with `@` until it is edited. Loading SHALL NOT fail on it, rewrite it or drop it.

#### Scenario: Separator in a new alias is refused
- **WHEN** an edit assigns the alias `logs/app`
- **THEN** it fails with a typed alias field error naming the forbidden character, and the store revision does not change

#### Scenario: Legacy alias with a space loads and is flagged
- **WHEN** a store whose favorite has the alias `my logs` from an earlier build is loaded
- **THEN** the load succeeds, the favorite is found by searching `my logs`, and its observation marks the alias as not usable with `@`

#### Scenario: Case variants are one alias
- **WHEN** a favorite has the alias `logs` and another edit assigns `LOGS`
- **THEN** the edit fails with a typed alias conflict, and `@LOGS/x` resolves below the favorite whose alias is `logs`
