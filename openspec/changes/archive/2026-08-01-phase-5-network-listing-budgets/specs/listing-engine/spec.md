## MODIFIED Requirements

### Requirement: Streaming enumeration sessions
Enumeration SHALL run on a worker thread that obtains the provider's `ListingStream` and pulls it in batches into the table, so windowed queries return partial results immediately while enumeration continues; the generation counter bumps as batches land. Query calls MUST NOT block on provider I/O. Obtaining the stream and waiting for the first batch MUST NOT permanently block the thread that starts the session (see listing-deadlines).

#### Scenario: Partial results before completion
- **WHEN** a slow provider is mid-enumeration
- **THEN** `query_window` returns already-landed rows with the current generation instead of blocking

#### Scenario: Batching holds for a stream that cannot report a remaining count
- **WHEN** a directory is enumerated through a provider whose `ListingStream` reports no lower size bound (as `std::fs::ReadDir` does)
- **THEN** the number of landed batches — and so the number of view rebuilds and `ListingUpdated` emissions — grows as ⌈entries / batch size⌉, never one batch per entry. It is NOT ⌈entries / batch size⌉ + 1 *exactly*: an idle-flush window legitimately closes a batch early whenever the batching thread is descheduled mid-batch, which is how a slow provider's partial results surface promptly — so the guard fixes the entry count and asserts an absolute cap (32 emissions for 5 000 entries, against an ideal of 6) rather than the ideal itself.

#### Scenario: Enumeration cost does not grow super-linearly in entries
- **WHEN** enumeration runs over increasing entry counts, with and without an active filter
- **THEN** the per-entry work stays proportional to the entry count, with no quadratic term from re-filtering or re-sorting the accumulated view once per landed entry or once per batch. Verified by counting filter evaluations across entry counts deterministically rather than by timing them; the wall-clock side is recorded in `docs/benchmarks.md` and gated in CI by `helm-cli bench --check`.

#### Scenario: Query window during delayed list
- **WHEN** the provider delays producing a listing stream or first batch
- **THEN** `query_window` on the session still returns promptly (empty or partial) without waiting for that delay to end
