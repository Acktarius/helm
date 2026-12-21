# crash-simulation Specification

## Purpose
TBD - created by archiving change phase-3a-i-write-path-harness. Update Purpose after archive.

## Requirements

### Requirement: An in-flight write can be abandoned at a chosen instant
The harness SHALL let a test abandon a write handle at a chosen point — after a given number of bytes or a given number of calls — simulating a process that died mid-operation, and then **inspect the resulting state of the medium**.

This is what makes a data-safety claim testable rather than asserted. "A cancelled operation leaves no orphaned partial state" (`ARCHITECTURE.md` §8.5) is only meaningful if a test can produce the abandonment and then look at what survived.

#### Scenario: Abandoning mid-write leaves nothing at the final name
- **WHEN** a write is abandoned after some bytes have been accepted
- **THEN** inspecting the medium shows no entry at the destination path

#### Scenario: Abandoning does not corrupt an existing file
- **WHEN** a write targeting an existing path is abandoned partway
- **THEN** the original content is still readable in full

#### Scenario: The medium can be inspected for leftovers
- **WHEN** a test abandons a write and then enumerates the destination's directory
- **THEN** it can assert exactly what remains, including whether any temporary artefact was left behind

### Requirement: Abandonment is available for both in-memory and real providers
The mechanism SHALL work against the in-memory provider — where it is exact and deterministic — and against a real filesystem provider, where a test inspects a temporary directory after abandoning a handle. Otherwise the guarantee would be proven only where it is easy and left unverified where it matters.

#### Scenario: The same abandonment assertion holds on a real filesystem
- **WHEN** the abandonment scenarios run against the real-filesystem provider in a temporary directory
- **THEN** they hold identically to the in-memory provider

### Requirement: The limits of this substrate are stated, not implied
This capability provides **abandon-and-inspect at the provider** and **kill-at-checkpoint at the engine**. Both scopes SHALL be documented, together with what neither covers.

What remains outside it SHALL be stated plainly: a checkpoint is an item boundary, so no simulation here exercises resuming *within* a single file — that requires a resume offset the write contract deliberately does not offer (ADR-0013). Simulated kills also terminate a thread of execution rather than cutting power to a device, so they do not exercise the storage stack's own write-ordering guarantees.

Describing a foundation as a finished building is how a project ends up believing it has a guarantee it never built.

#### Scenario: The documented scope matches what exists
- **WHEN** a reader consults this capability's documentation
- **THEN** it states that both provider-level abandonment and engine-level kill-at-checkpoint are covered, and names what is not: within-item resumption and device-level power loss

#### Scenario: The stated limit matches the checkpoint granularity
- **WHEN** the documentation describes what a kill point is
- **THEN** it says an item boundary, and explains that this follows from atomic publish rather than being an arbitrary choice

### Requirement: The engine can be killed at every checkpoint and restarted
The harness SHALL be able to terminate a running operation engine at each of a job's checkpoints in turn, without unwinding, and reopen its queue afterwards. For every such kill point the invariants SHALL be asserted: no data loss, no half-written file presented as complete, no orphan artefact, and a queue that resumes or rolls back cleanly.

This is `ARCHITECTURE.md` §8.1's crash-safety simulation, in the spirit of deterministic simulation testing: the interesting failures are not random, they are at the barriers, so every barrier is visited rather than sampled.

#### Scenario: Every checkpoint of a multi-item job is visited
- **WHEN** a job with several items is run repeatedly, killed at a different checkpoint each time, and its queue reopened
- **THEN** each run ends with every destination either complete or absent, and the resumed job reaches a correct final state

#### Scenario: A kill mid-item leaves no orphan
- **WHEN** the engine is killed while an item is mid-write and the queue is reopened
- **THEN** recovery removes the staging artefact and no leftover entry remains in the destination's parent

#### Scenario: A kill inside a parallel batch leaves no orphan and loses no completed item
- **WHEN** a job runs several items concurrently and the engine is killed after the batch's staging records are durable and after some, but not all, of the batch's items have completed, and the queue is reopened and resumed
- **THEN** every in-flight item's staging artefact is removed, no completed item is executed again, no item is skipped, and the resumed job reaches the same final state as an uninterrupted run

#### Scenario: A kill between publication and the completion record resumes cleanly under every policy
- **WHEN** the engine is killed after an item's destination is published and before its completion is recorded, serially and inside a parallel batch, and the job is resumed under each conflict policy
- **THEN** the resumed job reaches the same final state as an uninterrupted run, with no renamed duplicate, no conflict question, no extra skip and no failure caused by its own output

#### Scenario: A move that finished before the kill is not repeated
- **WHEN** the engine is killed after a same-volume move renamed its item and before its completion is recorded, and the job is resumed under any conflict policy
- **THEN** the item counts as done when its source is gone and its target holds an entry of the planned size, no policy is applied to it, and undo leaves it in place
- **AND** a target of another size is not taken for the moved file

### Requirement: Simulated crashes do not unwind
An engine-level crash simulation SHALL terminate without running destructors, so that `Drop`-based cleanup does not execute.

A test that simulates a crash by panicking would exercise the unwinding path — where `WriteHandle::Drop` already abandons cleanly — and would therefore pass while proving nothing about the case that produces orphans. The distinction between a panic and a kill is the whole point of the exercise.

#### Scenario: The abandoning drop does not run
- **WHEN** a crash is simulated at a point where an in-flight write handle exists
- **THEN** the handle's cleanup does not execute, and the artefact it would have removed is present before recovery runs

#### Scenario: Recovery, not unwinding, is what cleans up
- **WHEN** the queue is reopened after such a crash
- **THEN** the artefact is removed by recovery, and the test asserts that it existed beforehand
