## MODIFIED Requirements

### Requirement: A resolved entry id is recorded against the enumeration it came from

A component that resolves an `EntryId` and stores it as a tab's cursor or selection SHALL record, with it, the enumeration that id was resolved from — obtaining the id and the enumeration's epoch from a single, indivisible read of the listing.

This is the write-side counterpart of the read rule above, and it exists because the two failure directions are not symmetric. Storing a **current** id against a **superseded** epoch makes every epoch-checked reader treat it as absent, so the user is told nothing is chosen for a cursor or selection they can see. Storing a **superseded** id against a **current** epoch is worse: it leaves nothing for any reader to refuse, so the alias is blessed and acted upon.

Reading the epoch and resolving the id as two separate reads of the listing does not satisfy this: a `Rescan` may commit between them, which is reachable in ordinary use wherever a resolution runs against a listing that is still streaming.

This requirement governs **every** path that resolves an id and stores it — whether the id is found by basename (restoring a persisted session, and the find commands that land a cursor or feed hits into the selection) or taken from the active view (the pattern, invert and select-all commands, and every cursor movement). A command that stores an id it did not resolve from the listing — toggling the selection of the entry the cursor already names, for instance — performs no such read and is outside this requirement.

#### Scenario: A rescan landing while a jump waits for its listing leaves a usable cursor
- **WHEN** `find.jump` navigates to a hit's parent and a `Rescan` re-enumerates that directory while the jump is still waiting for the listing to yield the hit's name
- **THEN** the cursor the jump lands is resolvable by a file command afterwards, rather than being refused as belonging to a superseded enumeration

#### Scenario: A restored session's cursor and selection are usable
- **WHEN** a tab restored from a persisted session rebinds its cursor and selected basenames after its listing settles
- **THEN** a file command dispatched afterwards resolves them, whatever re-enumerations occurred while that listing was settling

#### Scenario: A selection made from the view survives a rescan racing the command that made it
- **WHEN** a select-all, invert or pattern-select command resolves the active view's ids and a `Rescan` commits between that command reading the tab's enumeration and resolving those ids
- **THEN** a file command dispatched afterwards acts on that selection, rather than refusing it as belonging to a superseded enumeration

#### Scenario: A cursor landed from the view survives the same race
- **WHEN** a cursor movement resolves the id at a view position and a `Rescan` commits between that command reading the tab's enumeration and resolving that id
- **THEN** a file command dispatched afterwards resolves the cursor entry, rather than refusing it
