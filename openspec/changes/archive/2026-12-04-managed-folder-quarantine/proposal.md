## Why

A reviewed plan is only useful if Helm can carry it out without risking data: undoably, rechecking every safety condition at the last moment, and surviving a crash in the middle. Plan: [managed-folders-plan](../../../../docs/managed-folders-plan.md), increment 4.

## What Changes

- `helm-cli managed apply <plan>` rechecks each folder and moves `quarantine` folders into a hidden quarantine folder inside their root, as operation-queue jobs with undo.
- `helm-cli managed restore <receipt>` puts a folder back; it refuses if the original location is occupied.
- `helm-cli managed purge` permanently deletes quarantined folders after a separate, explicit confirmation; `--trash` sends them to the OS trash instead.
- Interrupted moves are reconciled from the journal by folder identity.
- Per-root `quarantine_days` makes quarantined folders eligible for a later purge; nothing is purged without a purge command.

## Capabilities

### New Capabilities

- `folder-quarantine`: applying plans, quarantine, restore, purge and recovery.

## Impact

- `helm-core`: apply executor on `operation-engine` and `operation-undo`; purge through `vfs-write` and `os-trash`.
- `helm-api`: additive apply, restore and purge commands and job events (snapshot update).
- `helm-cli`: `managed apply`, `restore`, `purge`.

## Decision record

[ADR-0170](../../../../docs/adr/0170-move-managed-folders-through-recoverable-quarantine.md) records the quarantine, recovery, and purge design.
