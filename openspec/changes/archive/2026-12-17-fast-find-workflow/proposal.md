## Why
Make large filename searches fast while keeping all three Find tabs, visible depth and scope and trustworthy source information. Keep desktop and scripted searches predictable.

## What Changes
- Improve Auto selection and recovery. Preserve strict index requests.
- Reduce allocation and latency in content search and present results with clearer coverage.
- Put saved criteria management in easy reach. Retain the power controls in the approved revised mockup.

## Capabilities
### Modified Capabilities
- find-files
- desktop-find

## Impact
Rust core, desktop, existing CLI/TUI consumers, documentation and tests. No persistent index.

## Decision record

This change is recorded as [ADR-0208](../../../../docs/adr/0208-recover-incomplete-auto-name-searches.md).
