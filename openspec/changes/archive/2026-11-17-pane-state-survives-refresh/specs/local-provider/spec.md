## MODIFIED Requirements

### Requirement: Directory watch via notify
`LocalProvider::watch` SHALL return a channel-backed `WatchStream` of per-directory (non-recursive) events mapped to `Created`/`Modified`/`Deleted`, mapping ambiguous, coalesced, or overflowed backend events to `Rescan`, and dropping the underlying watcher when the stream's cancellation guard is dropped. The stream SHALL NOT report events for the provider's own staging names, which its `list` already hides (ADR-0014); a rename of a staging file onto its final name SHALL still report the final name as `Created`.

#### Scenario: Create event observed
- **WHEN** a watch is active on a temp dir and a file is created in it
- **THEN** the stream yields a `Created` (or `Rescan`) event for that directory within the test timeout

#### Scenario: Watch cancellation releases resources
- **WHEN** the `WatchStream`'s guard is dropped
- **THEN** the underlying `notify` watcher is dropped and the stream terminates

#### Scenario: Staging files are not reported
- **WHEN** a staging file is created in a watched directory, written, and renamed onto its final name
- **THEN** the stream yields no event naming the staging file and yields a `Created` event for the final name
