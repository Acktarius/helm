## 1. Typed dialog state and parsing

- [x] 1.1 Add test-first pure parsing and draft helpers for SFTP URLs, SMB URLs, UNC paths, type switching, derived SFTP nicknames, and all refusal cases in the capability spec.
- [x] 1.2 Add the unified `AddNetworkLocationOverlay` test-first, delegating SFTP saves and SMB preview/copy/open to the existing controllers while preserving focus, visible validation, stale-request safety, and secret-free fields.

## 2. Locations and shell wiring

- [x] 2.1 Add a keyboard-reachable **Add network location** action to the pane Locations menu and cover its no-navigation callback contract.
- [x] 2.2 Replace the separate discovered SFTP/SMB setup routes with one shell-owned typed draft, wire the unified modal and chord suppression, and remove presentation code made unreachable by that replacement.
- [x] 2.3 Match the existing desktop form/control vocabulary at wide and narrow sizes and add structural accessibility guards for the native dialog, explicit type selector, labels, alerts, and focus target.

## 3. Product proof and documentation

- [x] 3.1 Extend the existing desktop networking autorun/product loop to prove manual SFTP save through a fresh `Query::Connections` read and SMB preview/open through the core-owned assistance path; run `forge e2e run` green.
- [x] 3.2 Update the user guide and networking status document for the unified manual-add path, then run scoped frontend tests, typecheck/build, formatting, and affected Rust checks.
