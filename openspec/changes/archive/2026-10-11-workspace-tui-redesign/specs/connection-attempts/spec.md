## ADDED Requirements

### Requirement: Failed-folder retries preserve their owner outside the workspace borrow
Registered `connections.attempt.retry_listing` SHALL admit only the failed folder half of its retained successful connection. Command success SHALL mean admission, never folder success. Observation SHALL expose the same addressed attempt ID and immutable original admission generation as exclusive Pending `opening`, while core retains its independent connection/open/save/keychain outcomes and live credential privately. The existing bounded worker lifecycle SHALL probe metadata and listing through the captured concrete provider and relative path outside the workspace borrow. Completion SHALL validate the original owner and current exact Location/root/remote identity/provider ownership before changing only folder access. Retry SHALL start no new connection attempt or explicit re-authentication or remount, and SHALL perform no navigation, shortcut write or keychain write. Existing provider reconnect/backoff SHALL remain unchanged.

#### Scenario: Admitted retry leaves local work responsive
- **WHEN** the registered retry caller has returned admission and its mounted provider remains held
- **THEN** an ordinary registered local navigation command completes while the provider remains held, and an addressed query exposes Pending opening without a false terminal success

#### Scenario: Retry outcomes retain independent halves
- **WHEN** the folder remains denied or later becomes listable
- **THEN** the terminal folder result reflects that actual outcome, the same connection/open/save/keychain halves remain authoritative, and an explicit Open remains separate from probing

#### Scenario: Retention cannot evict a pending retry owner
- **WHEN** other attempts complete while the folder probe is pending or reconcile earlier in the same completion batch
- **THEN** terminal retention keeps its existing 128-result bound without evicting the pending owner or pruning its authenticated credential, and an explicit fresh-consent keychain retry can still use the original credential after reconciliation

#### Scenario: Duplicate and cancelled workers share the bounded resource budget
- **WHEN** a retry is active or its cancelled worker has not reported and been reaped
- **THEN** duplicate or reused owner admission is refused truthfully, and the shared 32-resource budget counts unique pending/retry/unreaped worker IDs once without evicting pending work

#### Scenario: Cancellation expiry and stale mounts cannot revive work
- **WHEN** a retry is cancelled, expires, loses its workspace or observes a removed/replaced mount or a stale owner completion
- **THEN** core preserves the separate halves with a truthful folder refusal where an owner remains, prevents late publication or navigation, and reaps completed worker resources without remounting

#### Scenario: Existing consumers observe the admission lifecycle
- **WHEN** CLI or the existing Desktop editor submits an addressed folder retry
- **THEN** ordinary CLI exec settles work, exec-nowait permits pending observation, and the Desktop observer and connecting-step poll consume pending then terminal folder outcomes while duplicate retry admission is disabled
