## ADDED Requirements

### Requirement: Published breadcrumbs and rows belong to the same listing source
The desktop SHALL publish a new listing source only with matching bounded pane chrome. A window-only streaming or scroll refresh SHALL NOT reuse chrome from a previous source. Identical-source updates SHALL retain the bounded window-only hot path. Initial reads SHALL retain the complete sorted reveal and truthful count contract.

#### Scenario: Navigation overtakes a window refresh
- **WHEN** a window refresh observes a new listing source before navigation chrome arrives
- **THEN** no frame pairs that source's rows with the previous folder's breadcrumb

#### Scenario: Same-source streaming stays bounded
- **WHEN** additional batches arrive within the displayed source
- **THEN** the panel refreshes only its bounded window without rereading chrome for every batch
