# Operation Engine — Performance Phase 2 Delta

## ADDED Requirements

### Requirement: Cross-mount local native fast copy
When `MountedProvider::fast_copy` routes source and destination to two distinct `LocalProvider` mounts, it MUST execute a native local fast copy bridging those mounts while enforcing source and destination root confinement and honoring `FastCopyOptions` (including `require_proof` for small files). Cross-mount copies involving any non-local provider MUST continue to fail closed with `Unsupported`.

#### Scenario: Cross-drive local copy uses native fast copy
- **WHEN** a copy runs from one `LocalProvider` mount to another `LocalProvider` mount through `MountedProvider::fast_copy`
- **THEN** the copy succeeds via the native fast-copy path (staging under the destination mount and publishing atomically)
- **AND** cross-mount copies where either endpoint is non-local still return `Unsupported`

### Requirement: Parallel disjoint moves and non-nested directory batches
When the provider supports `parallel_items() > 1`, the operation engine MUST batch consecutive unguarded, collision-free, pairwise-disjoint same-volume `MoveEntry` items (outside `MultiRename`), consecutive non-nested collision-free `EnsureDir` items, and consecutive non-nested `RemoveDir` items into homogeneous parallel batches while preserving parent-before-child creation, child-before-parent removal, cross-device move expansion fallback, and width-one undo-receipt equivalence.

#### Scenario: Multi-file same-volume move runs in a parallel batch
- **WHEN** a job moves N disjoint files within the same volume on a provider with `parallel_items() > 1`
- **THEN** the moves execute concurrently in a `StartedBatch` rather than one serial item at a time
- **AND** if any move returns `CrossDevice` (`Expanded`), the batch halts and that item expands serially without shifting sibling indices

### Requirement: Storage-tier-aware concurrency and parallel tree scans
`LocalProvider::parallel_items()` MUST scale concurrency from the underlying volume's `StorageTier` (throttling `Hdd`/`Removable` and `Network` while allowing higher concurrency on `Ssd`/`Nvme`), `space-usage` MUST scale its worker count from the provider's concurrency budget, and `plan::scan` MUST enumerate multi-directory copy and delete subtrees in parallel when `provider.parallel_items() > 1` while preserving deterministic output and `stop()` cancellation.

#### Scenario: Parallel tree scan matches width-one plan deterministically
- **WHEN** `plan::scan` scans a multi-subdirectory tree on a provider with `parallel_items() > 1`
- **THEN** the resulting plan matches the width-one scan's items and preserves pre-order directory creation and post-order directory removal
