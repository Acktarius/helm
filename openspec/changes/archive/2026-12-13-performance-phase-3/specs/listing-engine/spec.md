# Listing Engine — Performance Phase 3 Delta

## ADDED Requirements

### Requirement: Chunked pumping and adaptive merge batching
`ListingSession` MUST forward provider entries from its pump thread in chunks rather than one channel send per entry, and MUST grow its view-merge batch target adaptively after the first fast-paint batch (up to 65,536 entries) so large directories perform O(log N) view merges instead of O(N / 1024) linear splices while preserving immediate first-batch publication and trickle/deadline bounds.

#### Scenario: Large directory lands in O(log N) adaptive batches
- **WHEN** `ListingSession` enumerates a directory with tens of thousands of entries from a fast local provider
- **THEN** the first batch still lands promptly for immediate display
- **AND** subsequent batches double in size so total view merges remain O(log N) with identical sorted output
