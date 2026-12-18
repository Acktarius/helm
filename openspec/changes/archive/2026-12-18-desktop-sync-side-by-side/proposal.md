## Why

The flat desktop sync list hides which version will be overwritten and mixes two scan counts into one ambiguous status. Users need to compare the two files before approving changes.

## What Changes

Align matching paths, sizes and dates around a directional action selector. Explain conflicts, incomplete scans and the scope of filters and approval. Keep separate preview and approval.

## Capabilities

### Modified Capabilities

- `directory-sync` gains desktop presentation requirements.

## Impact

Desktop overlay, user guide and tests. Existing core, CLI, TUI and API contracts remain unchanged.

No ADR — non-architectural change
