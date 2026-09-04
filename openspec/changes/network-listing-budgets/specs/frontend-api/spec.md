## MODIFIED Requirements

### Requirement: Enumeration phase is observable over the API
The frontend API SHALL expose whether a tab's enumeration is streaming, slow
(waiting for first results past the indicator threshold), stalled (waiting past
the stall threshold), complete, cancelled, or failed, so a remote frontend can
show a working indicator, offer cancellation, or show an error without
in-process access to `ListingSession` internals. This MAY be fields on
`WindowResult` / workspace queries and/or dedicated events, but MUST be
queryable without blocking on provider I/O.

Stalled MUST be distinguishable from failed on the wire: a stalled enumeration
carries no listing error and is not complete, so a consumer cannot present it as
an error or as a finished listing. Cancelled MUST likewise be distinguishable
from failed, and carries no listing error.

#### Scenario: Slow phase visible to a query
- **WHEN** a tab's enumeration has entered the slow phase and a window/workspace query is issued
- **THEN** the response indicates the slow enumeration state

#### Scenario: Stalled phase visible to a query
- **WHEN** a tab's enumeration has entered the stalled phase and a window query is issued
- **THEN** the response indicates the stalled state, reports no listing error, and does not report completion

#### Scenario: Cancelled phase visible to a query
- **WHEN** a tab's enumeration has been cancelled and a window query is issued
- **THEN** the response indicates the cancelled state and reports no listing error

#### Scenario: Provider failure is visible
- **WHEN** enumeration fails because the provider reported an error
- **THEN** a subsequent query reports failed with the typed listing error rather than appearing indefinitely incomplete

#### Scenario: Every phase round-trips on the wire
- **WHEN** the public API schema snapshot is generated and each enumeration phase is serialized and deserialized
- **THEN** every phase, including stalled and cancelled, round-trips unchanged and appears in the snapshot

## ADDED Requirements

### Requirement: Typed command cancels a tab's listing
The frontend API SHALL expose a typed `Command::CancelListing` that cancels the
active pane's active tab's in-flight enumeration. It SHALL be a mutation variant
rather than a registry `Execute` id, so cancelling requires no command registry
entry and no key binding.

It SHALL carry no tab field, matching every sibling mutation variant
(`Navigate`, `SetSort`, `SetFilter`), which all act on the active tab. Callers
that target a specific tab SHALL use the existing addressing mechanism — activate
the tab, then dispatch the mutation — under which an unknown tab already fails
with the typed unknown-tab error at the activation step. Adding a tab field here
would fork the addressing model for one command.

Cancelling a tab whose enumeration has already finished SHALL succeed as a
no-op.

#### Scenario: Cancel stops a stalled tab's enumeration
- **WHEN** `Command::CancelListing` is dispatched while the active tab's enumeration is stalled
- **THEN** that tab's enumeration stops and a subsequent window query reports the cancelled phase

#### Scenario: Cancel is in the schema snapshot
- **WHEN** the public API schema snapshot is generated
- **THEN** it includes the cancel-listing command variant

#### Scenario: Cancel fails closed until a handler is attached
- **WHEN** `Command::CancelListing` is dispatched before its real handler exists
- **THEN** dispatch returns the existing typed not-wired error rather than reporting success
