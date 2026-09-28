## MODIFIED Requirements

### Requirement: The checkpoint is the item boundary
A checkpoint SHALL be recorded when an item completes, and the journal SHALL NOT claim durable progress within an item. Checkpoints are identified by item index: when several items of one job are in flight they MAY complete in any order, and resume SHALL start at the lowest-indexed item not recorded as complete and SHALL NOT execute again any item recorded as complete, whatever its index.

This follows from the write contract rather than being a free choice: publication is atomic per item (ADR-0012), so "item N is complete" is a fact the provider already guarantees, while a failed chunk is terminal for publication (ADR-0013), so there is no partial file any finer checkpoint could resume into. Recording a byte offset would record a position nothing can seek back to.

#### Scenario: Completed items are not redone
- **WHEN** a job is killed after four of ten items and the queue is reopened
- **THEN** resuming starts at the fifth item and does not rewrite the first four

#### Scenario: The interrupted item is redone in full
- **WHEN** a job is killed partway through writing an item and the queue is reopened
- **THEN** that item is executed again from its start, and the specification states this rather than implying resumption

#### Scenario: Items completed out of order are not redone
- **WHEN** items 5 and 7 of a job are recorded complete but item 6 is not, and the queue is reopened and resumed
- **THEN** resuming executes item 6 and then continues from item 8, and neither item 5 nor item 7 is written again

#### Scenario: An item published before the kill but not yet recorded complete is not redone
- **WHEN** an item's destination was published but the kill came before its completion was recorded, and the queue is reopened and resumed
- **THEN** resume finds the destination holding the source's content, records the item complete without writing it again, and neither applies the conflict policy to it nor reports it as skipped
- **AND** the recognised item's undo is recorded as unavailable, with a reason naming the file, so undo of that job is refused and removes nothing

### Requirement: A killed process leaves no orphan staging artefact
Before creating a write handle for an item, the engine SHALL journal the item's destination together with the staging tag it will pass to the provider, and SHALL make that record durable. The records of several items MAY be made durable together, by one durable write, provided that write completes before a write handle exists for any of those items. On recovery, the engine SHALL ask the provider to discard any incomplete write for each destination recorded as in flight, however many there are.

This is the case a `SIGKILL` produces and nothing else can see: the provider hides its staging names from its own listing (ADR-0014), so an orphan is invisible to the engine, while the provider cannot distinguish a dead process's leftovers from a live process's work in progress. Journaling the tag first is what closes the window — a tag read back from the handle could only be recorded after the handle, and therefore the staging file, already existed.

#### Scenario: A hard kill mid-write leaves nothing behind after recovery
- **WHEN** the process is killed without unwinding while an item is mid-write, and the queue is then reopened
- **THEN** recovery removes the staging artefact for that item, and the destination's parent directory contains no leftover entry under any name

#### Scenario: Another process's in-flight write is not disturbed
- **WHEN** recovery runs while a second writer holds an unrelated in-flight write in the same directory
- **THEN** only artefacts matching the recorded tags are discarded and the second writer's work is untouched

#### Scenario: One durable write covers a batch of items
- **WHEN** a job starts a batch of items whose staging records are made durable together, and the process is killed while several of them are mid-write
- **THEN** recovery removes the staging artefact of every item of the batch that had not completed, and of none that had

## ADDED Requirements

### Requirement: Batched in-flight records remain readable
The journal SHALL represent a batch of in-flight items and out-of-order completions in a format its reader understands, and a current reader SHALL recover older journals — which record one in-flight item at a time — exactly as before.

#### Scenario: An older journal recovers unchanged
- **WHEN** a journal written before batched in-flight records existed is reopened by the current reader
- **THEN** the queue, cursor, in-flight destinations and undo state are reconstructed as the older reader would have reconstructed them

#### Scenario: A batch record round-trips through recovery
- **WHEN** a journal holding a batch in-flight record and some of that batch's completions is reopened
- **THEN** the reconstructed job lists exactly the incomplete items of the batch as in flight and the completed ones as done
