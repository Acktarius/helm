## Why

Developers still run out of space because Helm misses output created outside managed locations and a daily check can leave every large folder untouched. In one real checkout the scanner found nearly 9 GiB of build files, reported a total of 0 B and suggested a move on the same drive, which would free no space.

## What Changes

- Make **Developer Storage** the starting point. Choose drives, minimum free space and folders to monitor. Preview the effects and enable protection with one confirmation.
- Find build outputs, caches and temporary data where tools already write them. Leave paths, shell profiles, agent hooks and temporary environment variables alone. Keep existing Managed Folders commands and optional routing under Advanced.
- Check free space while Helm is closed, react to rapid growth and coordinate space requests from concurrent participating builds. Warn early when unrelated writers or insufficient safe cleanup put the reserve at risk.
- With explicit permission, permanently delete only verified, idle, disposable data in place. Keep existing quarantine and restore rules for other managed data. Protect running tools, projects, worktrees, evidence and unknown files.
- Show coverage gaps, unfinished measurements, actual free space, blocked items and cleanup outcomes. Offer **Free space now** and targeted repair.
- Start with Cargo, compiler caches and temporary files. Extend coverage to package caches, test output and review of inactive dependencies and virtual storage.

## Capabilities

### New Capabilities

- `developer-storage` covers per-drive reserves, concurrent job admission, eligibility, bounded in-place deletion and measured outcomes.

### Modified Capabilities

- `managed-folders` distinguishes existing lease-based pruning from explicitly authorized disposable data.
- `managed-folders-intake` adds in-place discovery and accurate partial totals.
- `managed-folders-schedule` adds independent pressure checks and verified schedule health.
- `managed-folders-view` makes protection and recovery the primary desktop and terminal experience.
- `managed-tool-wiring` isolates optional routing and reversible migration from protection.
- `managed-sessions` handles completion and uncertain ownership without requiring exit hooks.
- `managed-project-rules` extends existing protections to approved scan locations.

## Impact

Changes span `helm-core`, `helm-platform`, `helm-api`, `helm-ops`, `helm-cli`, desktop, TUI, test fixtures, settings guides and native user schedulers. Existing files, hooks, scheduled policies, command IDs and saved plans retain their meaning. Upgrading grants no new deletion rights. No background service or new third-party dependency is assumed.

## Decision record

[ADR-0205](../../../../docs/adr/0205-protect-developer-storage-in-place.md) records the decision to protect developer storage in place and keep cleanup permission separate from tool routing.
