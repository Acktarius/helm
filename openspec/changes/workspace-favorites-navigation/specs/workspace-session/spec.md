## MODIFIED Requirements

### Requirement: Directory hotlist
The workspace SHALL maintain an ordered collection of stable-ID directory favorites loaded from an attached `HotlistStore`. `Query::Hotlist` SHALL expose paged ordered entries and store revision. Commands SHALL persist a captured folder immediately and navigate an explicitly addressed pane/tab to a favorite by ID. Omitted capture arguments SHALL resolve the active tab once at dispatch. Labels SHALL NOT be identity: adding the same name at another target SHALL retain both records; adding an existing typed target SHALL reveal its existing record without replacement. Legacy name-based `hotlist.go` SHALL work only for an unambiguous label and SHALL report ambiguity otherwise. `hotlist.add` MUST report success only after durable success; without a store or on failure it MUST leave the live list unchanged and return a typed error. Non-folder routes without durable identity SHALL refuse new favorites rather than saving stale underlying paths.

#### Scenario: Navigate to a hotlist entry
- **WHEN** a persisted favorite pointing at `/a/b` is activated by ID on a tab at `/x`
- **THEN** the addressed tab navigates to `/a/b` through the shared folder-navigation path

#### Scenario: Added entry survives workspace reconstruction
- **WHEN** one workspace adds its captured folder, is destroyed, and another attaches the same store
- **THEN** a fresh paged query returns that record with the same stable ID and `hotlist.go` can navigate through it

#### Scenario: Failed persistence is not false success
- **WHEN** the attached store cannot save an added folder
- **THEN** `hotlist.add` returns a typed error and both the live list and prior durable list remain unchanged

#### Scenario: No store refuses mutation
- **WHEN** `hotlist.add` is dispatched without an attached store
- **THEN** it returns a typed no-store error and does not create an in-memory-only favorite

#### Scenario: Legacy name is ambiguous
- **WHEN** `hotlist.go` is invoked by name `src` and two favorites share that label
- **THEN** the command reports ambiguity without navigating and exposes stable IDs for disambiguation

#### Scenario: Add respects an inactive pane context
- **WHEN** Add current was opened for a captured inactive pane folder and another pane is active when it is submitted
- **THEN** only the captured folder is saved, or a stale capture is refused; the other active folder is not substituted

#### Scenario: Virtual route cannot save stale content
- **WHEN** Add is invoked on a non-folder route without supported durable identity
- **THEN** the command returns typed unavailability and does not bookmark the route's hidden prior filesystem path
