## Why

Windows can put an absolute UNC path on the file clipboard when a user copies a file from a Samba share. Helm reads the offer but rejects the path before queuing the copy.

## What Changes

- Accept ordinary and extended Windows UNC paths as external paste and drop sources.
- Read the specified share through the Windows filesystem and retain the existing queue and conflict rules.

## Capabilities

### Modified Capabilities

- `file-interchange` accepts native Windows network paths for file imports.

## Impact

The Windows VFS and shared core import path change. The desktop and CLI keep their current command shapes.

## Decision record

[ADR-0151](../../../../docs/adr/0151-route-windows-unc-file-imports-through-native-shares.md) records the Windows UNC routing decision.
