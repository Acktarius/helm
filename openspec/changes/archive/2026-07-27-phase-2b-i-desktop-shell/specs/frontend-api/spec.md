## MODIFIED Requirements

### Requirement: API additions stay transport-neutral
Every API addition MUST be expressible over a socket: no handles, raw pointers, shared memory, or same-process callbacks may appear in `Command`, `Query`, `Event`, or their payloads, and events MUST remain invalidation-shaped so a consumer can recover by re-querying after a missed event. This keeps the post-MVP remote-core topology open.

This now has a second, in-process consumer that could tempt a shortcut. A desktop shell shares an address space with core, so passing a handle or a callback across the boundary would work — and would silently foreclose the remote-core topology while every test still passed. **An addition made for the desktop shell is held to exactly the same rule as one made for a socket**, and the shell's proximity to core is never a reason to relax it.

#### Scenario: Payloads are plain data
- **WHEN** the public API surface is inspected
- **THEN** every command, query, event, and payload type is plain serializable data with no process-local references

#### Scenario: A dropped event is recoverable
- **WHEN** a consumer misses an event and then re-queries the affected tab
- **THEN** the query returns current state, so no state is reachable only through the event stream

#### Scenario: An in-process frontend gets no shortcut
- **WHEN** an API addition is made to serve the desktop shell
- **THEN** it carries plain data only, with no same-process handle or callback, and the snapshot guard records it like any other addition
