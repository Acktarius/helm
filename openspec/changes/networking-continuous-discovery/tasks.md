## 1. Decision and public event contract

- [x] 1.1 Write the accepted ADR that supersedes ADR-0039's continuous-browse deferral while preserving one-shot CLI discovery and candidate-not-Location policy; update the ADR index/backlinks before production code.
- [x] 1.2 Test-first: add transport-neutral `LocationsChanged { generation }` to `helm-api`, map a global workspace event through core and the desktop pump, regenerate TypeScript/schema snapshots, and prove missed-event recovery through `Query::DiscoveredLocations`.

## 2. Continuous discovery worker

- [x] 2.1 Test-first: extend socket-free fake discovery with deterministic scripted snapshots and browse-count evidence while preserving existing fixed/JSON fixture behavior.
- [x] 2.2 Test-first: move the bounded normalized discovery result behind shared state and implement one idempotent opt-in workspace worker with injected timing, atomic generation changes, equal-snapshot suppression, debounced invalidation, and bounded stop/join on workspace drop.

## 3. Desktop lifecycle and live menu

- [ ] 3.1 Test-first: start continuous discovery in every desktop workspace-construction branch after probe injection, retain worker startup failures as visible diagnostics, and prove network I/O never holds the shell command mutex.
- [ ] 3.2 Test-first: route `LocationsChanged` in the frontend, make a mounted Locations overlay re-query the cached snapshot on revisions, remove its one-shot discover command, and prove late arrival/removal plus partial-error and action behavior.

## 4. Documentation and product loop

- [ ] 4.1 Update the networking plan, MVP/operator/user docs, module docs, and downstream consumer inventory to describe desktop-lifetime continuous discovery, bounds, honest limits, and unchanged one-shot CLI behavior.
- [ ] 4.2 Extend the deterministic desktop networking autorun so a service appears on a later fake browse and is observed through worker → cache → debounced event → API query → still-open menu before its real SFTP prefill action; make `forge e2e run` green and record scoped test evidence.
