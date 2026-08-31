# selection-model delta — perf-scroll-and-flicker

## MODIFIED Requirements

### Requirement: Selection resets when entry ids are reassigned

Selection and cursor MUST be cleared when a tab navigates to a different
path, and when a listing is re-enumerated by a `Rescan`, because `EntryId`s
are only stable within one enumeration of one directory.

The reset MUST hold for **every** reader of a tab's cursor and selection, not
only for readers that take the mutable path. A reader that resolves cursor or
selection while the tab's enumeration epoch differs from its listing
session's MUST treat them as absent rather than resolving ids that belong to
the superseded enumeration. `EntryId` carries no generation tag, so a
superseded id does not fail on its own — it silently names whatever entry now
occupies that numeric slot, which is why the epoch, and not the id, is what a
reader must check (ADR-0011).

Clearing the state MAY remain lazy — performed on the next access that can
mutate the tab — provided that no reader in the meantime can resolve a
superseded id. The bounded list-window query SHALL be such a reconciling
access: before answering, it reconciles the queried tab against its session's
enumeration epoch exactly as the command path does (clearing superseded
state, rebinding the cursor onto the entry carrying its recorded basename
when one exists, and cancelling any directory-size job captured against the
superseded enumeration), so the panels' poll answers with the reconciled
cursor rather than reporting an absent cursor and selection until the next
command.

#### Scenario: Navigation clears selection

- **WHEN** a tab with a non-empty selection navigates to another directory
- **THEN** the selection is empty

#### Scenario: Rescan clears selection

- **WHEN** a watch `Rescan` re-enumerates the tab's directory
- **THEN** the selection is empty rather than referring to reassigned ids

#### Scenario: A superseded id is not resolvable between the rescan and the next cursor command

- **WHEN** a watch `Rescan` re-enumerates the tab's directory and the tab's
  cursor and selection are read before any cursor, selection or navigation
  command has run against that tab
- **THEN** they resolve to nothing, rather than to the entries now occupying
  the slots the superseded ids name

#### Scenario: A superseded cursor or selection is not persisted by basename

- **WHEN** the session is captured while the tab's enumeration epoch differs
  from its listing session's
- **THEN** the snapshot records no cursor name and no selected names, rather
  than the basenames of the entries now occupying those slots

#### Scenario: The bounded window query reconciles like a command

- **WHEN** a watch `Rescan` re-enumerates the tab's directory and the tab's
  bounded list window is queried before any command has run against that tab
- **THEN** the query reconciles the tab first and answers with the cursor
  rebound to the entry carrying its recorded basename (when that name still
  exists in the new enumeration), an empty selection, and no id resolved from
  the superseded enumeration — instead of a window with no cursor at all
