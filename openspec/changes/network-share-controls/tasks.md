## 1. Exact SMB identity

- [x] 1.1 Preserve structured SMB endpoint identity from platform mounts through core/API, replace substring/fallback matching across Open/status/reconnect/discovery, update every consumer and snapshot, and prove sibling-share/host/escaped-name regressions with failing-first tests.

## 2. OS share operations

- [x] 2.1 Implement bounded injectable OS SMB browse/disconnect services with typed outcomes/capabilities, production Linux GIO/GTK and supported macOS/Windows facilities, cancellation/timeouts, safe parsing, and native-adapter/fake tests; connect the production service to workspace construction for task 3.1's command callers.

## 3. Shared commands and lifecycle

- [x] 3.1 Wire shared server/share state, bounded browse and per-share disconnect commands/queries through core/API/CLI and desktop service injection; guard active transfers, reconcile affected panes/views, preserve saved/sibling state, update generated types/snapshots/TUI consumers and prove production command outcomes with fixture tests.

## 4. Places server browser

- [ ] 4.1 Implement persistent server entries, direct connected shortcuts, server drill-in/filter/back/refresh/manual-entry, per-share Open/Connect/Disconnect/Save-or-Edit/Copy actions, readable identities, stale-request/busy guards and accessible keyboard focus with focused regression tests.

## 5. Connect to server dialog

- [ ] 5.1 Implement address-first parsing and preserved protocol drafts, SMB share picker/manual entry, consistent Connect and open and Save only, explicit save/startup dependency, SFTP keychain/password/host-key flow and target-pane continuity, Advanced/details/footer layout, connection-manager SMB disconnect, and focused failing-first tests.

## 6. Product acceptance

- [ ] 6.1 Extend the existing headless fixtures and native desktop harness with network-share-controls acceptance, repair stale related network e2e assertions for the intentional new behavior, assert distinct share markers and disconnect/saved/pane outcomes, and deliver a green forge e2e run.

## 7. Documentation and contracts

- [ ] 7.1 Update networking/user/developer guides and examples for the completed behavior and platform limitations, reconcile all touched capability specs and compatibility notes, and record verification and ADR inputs without unrelated cleanup.
