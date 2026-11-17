## MODIFIED Requirements

### Requirement: VfsName exact round-trip with lossy display
`helm-vfs` SHALL provide a `VfsName` type retaining a platform-native name with total ordering, exact `as_os_str()` round-trip for operations, and a cached-free `display()` producing lossy UTF-8 for presentation. Native names SHALL be immutable shared values: cloning a captured name SHALL share its native storage instead of allocating another native string. Equality, ordering and hashing SHALL depend on the native value, and a clone SHALL retain that value after its original owner is dropped.

#### Scenario: Exact bytes preserved
- **WHEN** a `VfsName` is created from a non-UTF-8 `OsStr`
- **THEN** `as_os_str()` returns the identical value and `display()` returns a lossy UTF-8 string

#### Scenario: Captured names share storage
- **WHEN** a listed native name is cloned into a large chosen set
- **THEN** those clones share the native name storage and preserve the exact value after the listing's owner is dropped

#### Scenario: Ownership does not affect value semantics
- **WHEN** equal and distinct native names are constructed and cloned
- **THEN** equality, total ordering and map-key hashing depend on their native values rather than storage addresses
