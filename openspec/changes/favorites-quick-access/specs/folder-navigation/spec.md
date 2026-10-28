## ADDED Requirements

### Requirement: Core provides a bounded quick-menu view of folder destinations
Core SHALL answer a quick-menu view of the shared folder query for a captured pane/tab without directory listing, metadata probing, network requests or store rereads. The view SHALL contain, in this order: favorites in saved order presented as one Ungrouped section followed by one section per group in saved group order, limited to the first 12 favorite rows of that flattened order; up to 5 session recents in recent-visit order; a Suggested section slot of at most 5 rows that is absent until a suggestion source exists; and a final More entry. Adding the Suggested section SHALL NOT move favorite or recent rows. A destination SHALL appear at most once, in the first section that lists it, using the same typed-target identity rules as the picker. Grouping SHALL precede dedupe and the cap; the first record encountered in that grouped sequence supplies its ID and metadata. Existing Browse global-first duplicate winners and F1 raw saved-record pages SHALL remain unchanged. Recents SHALL exclude displayed favorite targets and the captured tab's current folder and SHALL be absent when recent-folder recording is disabled. Group sections SHALL carry the group name and SHALL be omitted when none of their favorites fall inside the cap. The view SHALL report the store revision and unique-destination favorite total/shown/omitted counts for its actual deduped projection, and SHALL carry stable favorite IDs or typed targets usable by activation and pick-only resolution with the original captured context. Store revision SHALL be observational, not an activation precondition; favorite activation SHALL resolve the current cached ID rather than impersonate a Browse search result. Usage SHALL NOT reorder favorites in this view.

#### Scenario: Cap keeps saved order and reports the rest
- **WHEN** 40 favorites exist in three groups and the quick-menu view is requested
- **THEN** exactly the first 12 favorites of the Ungrouped-then-groups saved order are returned under their section names, and the view reports 28 omitted favorites

#### Scenario: Recents are deduplicated and exclude the current folder
- **WHEN** six recent folders exist, one of them is a displayed favorite and another is the captured tab's current folder
- **THEN** the Recent section holds at most the four remaining recents, and neither the favorite nor the current folder is repeated

#### Scenario: Warm view does no I/O
- **WHEN** the quick-menu view is requested for 1,000 favorites, including disconnected remote favorites
- **THEN** no provider listing, metadata or connection call occurs and the reply contains no more than 12 favorite rows, 5 recent rows and 5 suggested rows

#### Scenario: Suggested slot is empty without a source
- **WHEN** no folder-suggestion source is present
- **THEN** the view contains no Suggested rows and no empty Suggested header

### Requirement: Quick-key digits map to fixed favorites independent of the cap
The quick-menu view SHALL include the complete assigned quick-key slot map (at most 9 entries of slot digit to stable favorite ID), including slotted favorites outside the 12 displayed rows. Activating a slot digit SHALL resolve the same favorite ID as 8b's picker-scoped quick key, regardless of filters, the cap or position. The view SHALL NOT assign letter mnemonics or derive accelerators from labels.

#### Scenario: Slotted favorite beyond the cap
- **WHEN** favorite 30 in saved order holds slot 3 and the quick-menu view is requested
- **THEN** the slot map lists digit 3 for that favorite's ID, and activating digit 3 opens that favorite although it is not among the displayed rows

#### Scenario: Reordering does not move a digit
- **WHEN** favorites are reordered after slot 2 was assigned
- **THEN** digit 2 still identifies the same favorite ID

### Requirement: Core reports whether a pane's current folder is saved
Core SHALL determine, for each pane's active tab, whether its current folder's typed target equals the target of one or more favorites. The determination SHALL use an in-memory index maintained per store revision, SHALL perform no I/O, and SHALL NOT canonicalize paths or compare display text. It SHALL report the first matching favorite in saved order (ID, label, optional group name) and the count of any further matching favorites. Remote folders SHALL match only by durable saved-connection identity and provider-relative path. Virtual routes, find-result listings and routes without a durable folder identity SHALL report no match. A store load failure SHALL report an unavailable state, never "not saved".

#### Scenario: Saved folder is recognized without I/O
- **WHEN** the left pane navigates to a folder that is the target of favorite `Helm`
- **THEN** the left pane's observation reports `Helm` with its ID and zero further matches, and no provider call is made for the determination

#### Scenario: Case-distinct targets on a case-sensitive provider
- **WHEN** a favorite targets `/data/Logs` and the pane shows `/data/logs` on a case-sensitive provider
- **THEN** no match is reported

#### Scenario: Store change updates the indicator
- **WHEN** another process removes the favorite for the current folder and the store refresh is observed
- **THEN** the pane observation reports no match at the new revision without the store being reread for each pane query

#### Scenario: Failed store is not "not saved"
- **WHEN** the favorites store failed to load
- **THEN** the pane observation reports the unavailable state rather than an unsaved folder
