## ADDED Requirements

### Requirement: Captured destructive commands resolve atomically
`file.trash` and `file.delete_permanent` SHALL accept an optional plain `capture` scope while preserving existing confirmation settings, permanent-fallback classification and operation engine. Core SHALL validate pane/tab/source and selection ownership, and check directory generation, source and epoch and resolve the entire chosen set under ONE listing-table lock. It MUST NOT drop missing selected rows, consult a fresh cursor fallback, restore old marks or resolve a recycled slot after capture changes. Typed refusal SHALL enqueue no destructive job. Captured fed-Find commands SHALL address exactly the stable full-path hit from the same session and cursor and refuse changed or missing hit/session/overlay ownership without falling through to directory marks.

This pins operation request creation to observed listing ownership. It does not pin physical filesystem objects against later external path replacement after enqueueing. Strict refusal on any directory listing generation change is permitted; explicit cancellation and reopening captures fresh state.

Captured directory resolution SHALL copy native basenames under that same table lock and construct native targets internally; lossy display text MUST NOT select a distinct replacement-character alias. Native name arrays SHALL NOT cross the API boundary.

#### Scenario: A late watch replacement cannot retarget confirmation
- **WHEN** a real incremental watch deletes a chosen entry and recycles its slot immediately before confirmed row resolution, leaving the enumeration epoch unchanged
- **THEN** the captured command checks the changed generation inside the same table lock and refuses without enqueueing or deleting the replacement

#### Scenario: A deletion cannot reduce or redirect the chosen set
- **WHEN** a captured selected row disappears without replacement
- **THEN** confirmation refuses the whole operation instead of deleting only remaining marks or a fresh cursor fallback

#### Scenario: Fed Find acts on its visible full-path hit
- **WHEN** a fed pane has unrelated underlying directory marks and a captured hit is confirmed
- **THEN** Trash/delete acts on that exact hit and preserves unrelated directory marks; changed hit/session/overlay ownership refuses with all surviving files intact

#### Scenario: Legacy confirmation remains compatible
- **WHEN** null, empty or confirmed-only arguments omit capture
- **THEN** historical current-selection targeting and the existing confirmation/permanent-subset policy remain unchanged

#### Scenario: Native display aliases cannot retarget captured operations
- **WHEN** the chosen native name and a distinct valid-UTF name share the same lossy display
- **THEN** captured Trash/delete removes only the exact native chosen path and preserves the alias and unrelated bytes
