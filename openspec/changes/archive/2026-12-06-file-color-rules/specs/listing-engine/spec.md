## ADDED Requirements

### Requirement: The listing table keeps entry attributes from enumeration
The listing table SHALL store each entry's tri-state attribute flags (read-only, system, executable) in a packed column next to its existing flags. It SHALL take them from enumeration and watch metadata, and SHALL replace them when an entry is re-statted or re-inserted. Keeping attributes MUST NOT add provider calls. Sort, filter and hidden-entry visibility SHALL NOT read them. Window decoration MAY read them for the rows it returns.

#### Scenario: Attributes survive into the window decoration without extra calls
- **WHEN** a FakeVfs directory with declared attributes is enumerated and a window is requested
- **THEN** the decoration step sees each entry's declared attributes, and the FakeVfs call log shows only the enumeration's own calls

#### Scenario: A watch patch refreshes attributes
- **WHEN** a scripted watch event modifies an entry whose fixture attributes changed from writable to read-only
- **THEN** the next window's decoration sees the entry as read-only
