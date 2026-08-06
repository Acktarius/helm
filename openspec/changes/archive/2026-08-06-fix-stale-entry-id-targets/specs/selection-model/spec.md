## MODIFIED Requirements

### Requirement: Selection resets when entry ids are reassigned
Selection and cursor MUST be cleared when a tab navigates to a different path, and when a listing is re-enumerated by a `Rescan`, because `EntryId`s are only stable within one enumeration of one directory.

The reset MUST hold for **every** reader of a tab's cursor and selection, not only for readers that take the mutable path. A reader that resolves cursor or selection while the tab's enumeration epoch differs from its listing session's MUST treat them as absent rather than resolving ids that belong to the superseded enumeration. `EntryId` carries no generation tag, so a superseded id does not fail on its own — it silently names whatever entry now occupies that numeric slot, which is why the epoch, and not the id, is what a reader must check (ADR-0011).

Clearing the state MAY remain lazy — performed on the next access that can mutate the tab — provided that no reader in the meantime can resolve a superseded id.

#### Scenario: Navigation clears selection
- **WHEN** a tab with a non-empty selection navigates to another directory
- **THEN** the selection is empty

#### Scenario: Rescan clears selection
- **WHEN** a watch `Rescan` re-enumerates the tab's directory
- **THEN** the selection is empty rather than referring to reassigned ids

#### Scenario: A superseded id is not resolvable between the rescan and the next cursor command
- **WHEN** a watch `Rescan` re-enumerates the tab's directory and the tab's cursor and selection are read before any cursor, selection or navigation command has run against that tab
- **THEN** they resolve to nothing, rather than to the entries now occupying the slots the superseded ids name

#### Scenario: A superseded cursor or selection is not persisted by basename
- **WHEN** the session is captured while the tab's enumeration epoch differs from its listing session's
- **THEN** the snapshot records no cursor name and no selected names, rather than the basenames of the entries now occupying those slots

## ADDED Requirements

### Requirement: A resolved entry id is recorded against the enumeration it came from

A component that resolves a basename to an `EntryId` and stores it as a tab's cursor or selection SHALL record, with it, the enumeration that id was resolved from — obtaining the id and the enumeration's epoch from a single, indivisible read of the listing.

This is the write-side counterpart of the read rule above, and it exists because the two failure directions are not symmetric. Storing a **current** id against a **superseded** epoch makes every epoch-checked reader treat it as absent, so the user is told nothing is chosen for a cursor or selection they can see. Storing a **superseded** id against a **current** epoch is worse: it leaves nothing for any reader to refuse, so the alias is blessed and acted upon.

Reading the epoch and resolving the name as two separate reads of the listing does not satisfy this: a `Rescan` may commit between them, which is reachable in ordinary use wherever a resolution runs against a listing that is still streaming.

This requirement governs the paths that resolve entries **by basename**: restoring a persisted session, and the find commands that land a cursor or feed hits into the selection. Cursor-movement and selection commands resolve ids from the view rather than by name and are not required to be indivisible in the same way; a `Rescan` racing one of those yields a refusal, never an alias, and the next such command clears it.

#### Scenario: A rescan landing while a jump waits for its listing leaves a usable cursor
- **WHEN** `find.jump` navigates to a hit's parent and a `Rescan` re-enumerates that directory while the jump is still waiting for the listing to yield the hit's name
- **THEN** the cursor the jump lands is resolvable by a file command afterwards, rather than being refused as belonging to a superseded enumeration

#### Scenario: A restored session's cursor and selection are usable
- **WHEN** a tab restored from a persisted session rebinds its cursor and selected basenames after its listing settles
- **THEN** a file command dispatched afterwards resolves them, whatever re-enumerations occurred while that listing was settling

### Requirement: Feeding find hits into the selection replaces a superseded selection

`find.feed_to_listbox` SHALL add the hits whose parent is the active pane's directory to that pane's selection.

When the tab's enumeration epoch differs from its listing session's, the existing selection belongs to a superseded enumeration and SHALL be dropped rather than merged with the fed hits, because merging would combine ids from two enumerations into one set. The command remains additive in every other case.

#### Scenario: Feeding hits after a rescan yields the hits alone
- **WHEN** `find.feed_to_listbox` runs against a tab whose listing has been re-enumerated by a `Rescan` since the tab last reconciled, and that tab had a selection from before the rescan
- **THEN** the resulting selection contains exactly the fed hits, and a file command can act on it
