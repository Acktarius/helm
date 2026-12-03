## ADDED Requirements

### Requirement: Fixtures declare entry attributes
`FakeVfs` builder and TOML fixtures SHALL accept optional `readonly`, `system` and `executable` flags per entry, and SHALL report them through listing and metadata exactly as declared. An undeclared flag SHALL be reported as unknown, so tests can exercise every provider truth table without a real disk.

#### Scenario: Declared and undeclared attributes
- **WHEN** a TOML fixture declares `readonly = true` on `a.txt` and no attributes on `b.txt`
- **THEN** listing reports `a.txt` as known read-only with unknown system and executable flags, and `b.txt` with all three unknown
