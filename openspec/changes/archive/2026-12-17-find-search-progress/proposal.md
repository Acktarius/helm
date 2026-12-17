## Why

A folder listing can finish long before the last content check. The scanned entry count makes the remaining work unclear.

## What Changes

Show processed files against discovered candidates during content searches and retain elapsed time for every Find session. No counting pass or extra files opened.

## Capabilities

### Modified Capabilities

- `find-files`: report session progress.
- `desktop-find`: display progress and duration.

## Impact

Additive FindStatus fields for desktop, CLI and TUI.

No ADR — non-architectural change
