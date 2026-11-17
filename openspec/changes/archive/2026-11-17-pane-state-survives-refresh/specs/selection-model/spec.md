## MODIFIED Requirements

### Requirement: Keyboard ranges use a core-owned persistent anchor

Core SHALL support inclusive anchored Shift+Up/Down/PageUp/PageDown/Home/End ranges in current visible order. Reversal SHALL contract the range around its original anchor; Ctrl+Shift SHALL add the range to the selection captured before the gesture. Non-additive ranges SHALL replace visible marks while preserving hidden marks. Plain cursor movement, pointer selection, or sort/filter/session changes SHALL end the range session; a watch `Rescan` SHALL NOT, since it keeps the anchor's id. Page steps SHALL use current viewport capacity, clamp at boundaries and omit synthetic parent rows from marks. Source/epoch resolution SHALL be atomic and stale intent SHALL mutate nothing.

#### Scenario: Extend and reverse offscreen
- **WHEN** Shift+Down is followed by Shift+PageDown and then Shift+PageUp
- **THEN** the range remains anchored to the original current item and contracts using the current page step, including offscreen entries

#### Scenario: Additive range preserves earlier marks
- **WHEN** Ctrl+Shift navigation starts with independent marks
- **THEN** the inclusive range is added to the pre-gesture marks and reversing does not erase those marks

#### Scenario: Empty or changed view refuses stale indices
- **WHEN** the view is empty or a sort or filter change invalidates a pending range intent
- **THEN** no unrelated entry is selected and the next valid gesture establishes a fresh anchor


#### Scenario: A rescan does not end the range
- **WHEN** Shift+Down has marked two entries, a watch `Rescan` lands, and Shift+Down is pressed again
- **THEN** three entries are marked, including the two marked before the rescan

## ADDED Requirements

### Requirement: Selection resets on navigation and survives a rescan

Selection and cursor MUST be cleared when a tab navigates to a different
path, because `EntryId`s are only stable within one directory's listing
session. A watch `Rescan` does not reassign the ids of surviving entries (see
`listing-engine`), so it MUST NOT clear the selection or the cursor: marks on
entries that still exist stay marked, the cursor stays on its entry, and only
marks on entries the rescan found gone drop out, exactly as they do for an
in-place `Deleted` patch.

The enumeration-epoch guard stays as a defence for any future path that does
reassign ids. A reader that resolves cursor or selection while the tab's
enumeration epoch differs from its listing session's MUST treat them as absent
rather than resolving ids that belong to the superseded enumeration. `EntryId`
carries no generation tag, so a superseded id does not fail on its own — it
silently names whatever entry now occupies that numeric slot, which is why the
epoch, and not the id, is what a reader must check (ADR-0011). The bounded
list-window query SHALL reconcile the queried tab against its session's
enumeration epoch exactly as the command path does before answering.

#### Scenario: Navigation clears selection

- **WHEN** a tab with a non-empty selection navigates to another directory
- **THEN** the selection is empty

#### Scenario: Rescan keeps the selection of surviving entries

- **WHEN** three entries are selected, the cursor is on a fourth, and a watch
  `Rescan` re-enumerates the tab's directory in which one of the selected
  entries is gone
- **THEN** the two surviving selected entries are still selected, the cursor
  is still on the fourth entry, and the gone entry is not selected

#### Scenario: A relative move after a rescan starts from the cursor

- **WHEN** the cursor is on view row 40, a watch `Rescan` re-enumerates the
  tab's directory without removing that entry, and `cursor.down` runs before
  any other command
- **THEN** the cursor lands on the row after the one it was on, not on the
  first row or the parent entry

## REMOVED Requirements

### Requirement: Selection resets when entry ids are reassigned
**Reason**: A watch `Rescan` no longer reassigns the ids of surviving entries (`listing-engine`), so the rescan half of this requirement, and the scenarios that exercised a superseded enumeration, no longer describe reachable behaviour. Clearing on navigation and the epoch guard are carried into "Selection resets on navigation and survives a rescan".
**Migration**: None for users: marks and the cursor now survive a re-read. Code that relied on a rescan clearing the selection should treat a rescan like an in-place patch batch.
