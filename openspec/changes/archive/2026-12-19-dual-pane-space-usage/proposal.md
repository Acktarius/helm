## Why

The desktop hides Space usage on system disks. Starting a scan on another disk also removes the first pane's totals, preventing side-by-side comparison.

## What Changes

- Offer Space usage on local and system disks in either pane.
- Retain up to two scans, share results for covered folders and isolate replacement and clearing across independent trees.

## Capabilities

### Modified Capabilities

- `space-usage` permits two retained roots and waits for both from the CLI.
- `pane-layouts` offers the same view on both kinds of local disk.

## Impact

The workspace manages scans and listing registrations. The desktop picker, headless tests and user documentation change. No new dependencies or wire fields.

## Decision record

This change is recorded as [ADR-0212](../../../../docs/adr/0212-retain-one-space-usage-scan-per-pane.md).
