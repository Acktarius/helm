## Why

Two gaps remain. Killed agents and test runs leave child processes that keep folders locked, and an open session cannot prove its workers have stopped. And projects know best which of their own folders are build output or test evidence, but must never be able to make Helm delete things. Plan: [managed-folders-plan](../../../../docs/managed-folders-plan.md), increment 7.

## What Changes

- `helm-cli managed exec [--kind] [--repo] -- <argv>` runs a command with its own session folder and environment, in a Windows job object or a POSIX process group. When the command ends, Helm stops only that command's remaining children, records the end in the lease, and returns the command's exit code. Arguments run as an argv vector, never through a shell.
- A project may ship `.helm/managed.toml` to label folders inside the project (such as `target`, `.venv`, `test-results`) with a kind, recommend profiles, lengthen retention or mark folders `never_touch`. It cannot enroll roots, shorten retention, authorise actions, set environment variables or name programs.

## Capabilities

### New Capabilities

- `managed-exec`: supervised runs with their own session and child cleanup.
- `managed-project-rules`: confined, protection-only project labels.

## Impact

- `helm-platform`: job object and process group runners behind the existing process abstraction.
- `helm-core`: project rule loader reusing `project-places` discovery and confinement; report shows the source of each rule.
- `helm-cli managed exec`; docs and agent hook examples updated to prefer `exec`.

## Decision record

Recorded in [ADR-0183](../../../../docs/adr/0183-supervise-managed-exec-and-confine-project-rules.md).
