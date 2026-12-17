## Why

Repeated folder notes obscure the largest candidates. Users need to compare sizes across pages and understand what a cleanup plan could reclaim.

## What Changes

- Implement the approved Managed Folders preview with a compact table, a selected-folder inspector and a separate global review action.
- Sort and filter in the cached Rust inventory, returning bounded rows and measured totals. Keep unknown sizes explicit.
- Preserve the existing review, confirmation, quarantine, restore, Scan & Move and Operations flows.

## Capabilities

### Modified Capabilities
- `managed-folders-view` gains size comparison and scoped report summaries.

## Impact

Add optional query and response fields to the shared API, regenerate the schema and update the TUI caller. Cover the CLI workspace and desktop. No new dependencies or cleanup policy changes.

## Decision record

No ADR — non-architectural change
