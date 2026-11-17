## ADDED Requirements

### Requirement: Tabs observe filesystem changes and keep their state
Tabs SHALL open their listing sessions with watching enabled, so a tab reflects changes made outside Helm rather than going stale until a manual refresh. Providers that do not advertise the watch capability degrade to non-watching behaviour rather than failing. A watch `Rescan` SHALL keep a live tab's cursor and the selection of every entry that still exists.

#### Scenario: An external change reaches the tab
- **WHEN** a file is created in a watched tab's directory by something other than Helm
- **THEN** the workspace bus emits a listing event tagged with that tab, without a manual refresh

#### Scenario: Rescan through a live tab keeps the selection
- **WHEN** a watch `Rescan` re-enumerates a live workspace tab that has entries selected, all of which still exist
- **THEN** that tab's selection and cursor are unchanged, exercised through the workspace rather than only at the session level

#### Scenario: Non-watching providers still open
- **WHEN** a tab opens against a provider that does not support watching
- **THEN** the tab opens successfully and behaves as an unwatched listing

## REMOVED Requirements

### Requirement: Tabs observe filesystem changes
**Reason**: Its "Rescan through a live tab clears selection" scenario contradicts the new rescan contract. The rest is carried unchanged into "Tabs observe filesystem changes and keep their state".
**Migration**: None.
