## Why

On first opening a large folder, Windows may enumerate most files before its subfolders. The desktop currently paints those partial rows, then moves them down when folders arrive. The user chose a reading message with a count followed by one complete sorted list.

## What Changes

- Expose an additive initial-read count on bounded listing windows, without suppressing partial backend results.
- Keep initial desktop content rows and their scrollbar hidden while reading; display “Reading folder…” and the count instead.
- Reveal the sorted bounded window on completion, or retained partial results with explicit failure/cancellation state.
- Preserve completed cached listings during refresh. A retry before the first successful complete read remains an initial read.
- Keep Find results streaming and navigation/cancellation available.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `file-panel`: Stable initial directory presentation with visible reading progress.
- `frontend-api`: Additive initial directory-read progress on listing windows.
- `listing-engine`: Distinguish initial reads from refreshes backed by a complete snapshot.

## Impact

Rust listing sessions and API schema, generated desktop bindings, SolidJS file panel, scoped regression tests and headless/native product checks. CLI and TUI retain bounded streaming access. No dependencies or breaking command changes.

## Decision record

This change is recorded as ADR-0144 ([Desktop initial reads wait for a complete sorted snapshot](../../../../docs/adr/0144-desktop-initial-reads-wait-for-a-complete-sorted-snapshot.md)).
