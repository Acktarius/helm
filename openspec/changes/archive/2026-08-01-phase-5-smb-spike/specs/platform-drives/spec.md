## ADDED Requirements

### Requirement: CLI can filter enumerated drives by kind
`helm-cli drives` SHALL accept an optional `--kind` filter
(`system` | `local` | `network`) that prints only matching entries. An
optional `--require-network` flag SHALL exit non-zero when no network entries
remain after filtering (implies network filter when used alone).

#### Scenario: Kind filter narrows output
- **WHEN** `helm-cli drives --kind network` runs against a probe that has
  system, local, and network roots
- **THEN** only network roots appear on stdout

#### Scenario: Require-network fails closed when empty
- **WHEN** `--require-network` is set and no network volumes are present
- **THEN** exit status is non-zero and stderr explains that no network mounts
  were found
