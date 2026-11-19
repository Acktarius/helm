## ADDED Requirements

### Requirement: Optional operation-scoped identity observations
Providers SHALL offer an optional object-identity observation separate from cheap listing metadata. Its default SHALL use metadata identity, and unsupported identity SHALL remain absent. Mounted providers SHALL delegate the exact provider-relative path. Native Windows observations SHALL use a no-follow attribute handle and a rename-stable volume/file identity. Observations SHALL NOT authorize filesystem mutations or add per-entry work to ordinary enumeration.

#### Scenario: An explicit arrival has native identity evidence
- **WHEN** a local rename or mkdir needs cursor continuity while the fast listing omitted identity
- **THEN** a bounded operation-scoped observation supplies identity without enriching the whole directory
