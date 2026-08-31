## ADDED Requirements

### Requirement: Continuous discovery is proven through the desktop product loop

Desktop shell acceptance SHALL use a deterministic socket-free discovery probe
that changes across browses and SHALL prove the production continuous path from
workspace worker through bounded cache, `LocationsChanged` event bridge,
`Query::DiscoveredLocations`, and the open Locations menu. The run MUST begin
without the target candidate, observe it appear without executing a one-shot
discover command or reopening the menu, activate its real SFTP prefill action,
and print a machine-readable success token only after those domain and rendered
outcomes are fresh-query verified.

#### Scenario: Late fake service appears through the live path
- **WHEN** the networking autorun opens the Locations menu and the injected probe publishes an SFTP service on a later browse
- **THEN** the still-open menu renders the candidate after a locations-change event and the run succeeds without live multicast

#### Scenario: No-op worker cannot pass acceptance
- **WHEN** the continuous worker, cache replacement, event forwarding, frontend re-query, or candidate rendering is disabled
- **THEN** the success token is absent and the bounded acceptance run fails
