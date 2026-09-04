## MODIFIED Requirements

### Requirement: Navigation replaces the tab's listing session
Navigating a tab to a new path SHALL construct a new `ListingSession` for that
path and drop the previous one, rather than re-pointing the existing session.

For a Local target, navigation to a nonexistent, unreadable, or non-directory
path MUST leave the tab on its current path and return a typed error. The local
metadata preflight is expected to be fast and preserves the existing
fail-before-replace contract.

For a Network or Remote target, navigation MUST NOT call provider metadata
synchronously before opening the listing. It SHALL replace the tab promptly and
let the background listing report success, provider failure, Slow, or Stalled.
This split prevents an uninterruptible network metadata call from freezing the
command before observable listing state exists.

#### Scenario: Navigate changes the tab's path
- **WHEN** a tab at `/a` navigates to `/a/sub`
- **THEN** the tab's reported path is `/a/sub` and its window reflects that directory's contents

#### Scenario: Failed local navigation is non-destructive
- **WHEN** a tab at `/a` navigates to a local path that does not exist or is not a directory
- **THEN** a typed error is returned and the tab still reports `/a` with its prior contents and history

#### Scenario: Network navigation does not wait for metadata
- **WHEN** a tab navigates to a Network or Remote target whose provider metadata call would block
- **THEN** navigation returns after starting the background listing without entering provider metadata, and the listing can become Stalled and be cancelled

#### Scenario: Bad network target is an observable listing failure
- **WHEN** a Network or Remote target is missing, unreadable, or not a directory
- **THEN** navigation returns without blocking and the replacement listing reaches Failed with the provider reason rather than reporting false success
