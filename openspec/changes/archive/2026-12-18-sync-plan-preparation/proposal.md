## Why

On large comparisons, preparing a plan can take minutes. The desktop reports zero completed jobs while checking files, and browsing can silently dismiss the pending review.

## What Changes

Show proposed action counts and verification progress while the preview is read-only. Preserve the requested review while browsing. Continue to require explicit approval of the completed plan.

## Capabilities

### Modified Capabilities

- `directory-sync` — report progress during plan preparation.

## Impact

The core exposes optional progress on sync windows to desktop and terminal clients. Existing commands and final preview receipts stay compatible.

No ADR — non-architectural change
