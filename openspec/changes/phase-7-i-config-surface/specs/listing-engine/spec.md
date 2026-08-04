## ADDED Requirements

### Requirement: Hidden entries are governed by a predicate that composes with the filter

The listing view SHALL carry a hidden-entry visibility predicate, applied to
the `is_hidden` flag entries already carry, that composes with the substring
filter rather than replacing it. Toggling visibility SHALL emit the same
listing-changed event that a sort or filter change emits, so consumers
re-query through the path they already use, and SHALL preserve the cursor's
entry when that entry is still visible.

Composition is the point: quick-filtering a directory while hidden entries are
shown must narrow the same view, not reset it.

#### Scenario: Hidden entries are excluded by default

- **WHEN** a directory containing hidden and non-hidden entries is listed with
  visibility off
- **THEN** the view contains only the non-hidden entries, and the reported
  length matches

#### Scenario: Enabling visibility reveals hidden entries

- **WHEN** hidden-entry visibility is enabled for that listing
- **THEN** the view contains every entry, and a listing-changed event is
  emitted

#### Scenario: Filter and visibility compose

- **WHEN** hidden-entry visibility is enabled and a substring filter is then
  applied
- **THEN** the view contains exactly the entries matching the filter,
  including hidden ones

#### Scenario: Disabling visibility keeps an active filter

- **WHEN** a substring filter is active and hidden-entry visibility is turned
  off
- **THEN** the filter remains in effect and the view narrows to matching
  non-hidden entries only

#### Scenario: Sort order is unaffected by visibility

- **WHEN** hidden-entry visibility is toggled while a sort key is active
- **THEN** the remaining entries keep that sort order
