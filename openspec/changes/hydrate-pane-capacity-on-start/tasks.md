## 1. Shared drive-cache hydration

- [x] 1.1 Add a gated RED/GREEN test proving a shared cache-only read stays immediate while another handle probes, then make `DriveCache` cloneable with separate probe and snapshot locking.
- [x] 1.2 Add a concurrent-first-read regression test that proves shared handles publish one snapshot from exactly one probe; keep repeated-read, refresh, formatting, Clippy, and platform tests green.

## 2. Desktop startup and pane presentation

- [ ] 2.1 Add a gated desktop-shell RED/GREEN test proving startup hydration releases the workspace lock while the native probe is parked, then expose the bounded worker-backed hydration command through the actual Tauri handler.
- [ ] 2.2 Add frontend RED/GREEN coverage for pending, known, and settled-unavailable pane capacity; show `Checking space…` only during startup hydration and reuse the existing chrome-only refresh path for both panes.
- [ ] 2.3 Cover worker failure and overlapping full-projection/capacity-refresh ordering so startup hydration cannot replace rows, filter draft, cursor, held window, or a newer pane snapshot.

## 3. Product proof and verification

- [ ] 3.1 Update and run the exact release WebKit product test to prove both cold panes become known without opening Locations, remain aligned, and stay usable through the pending state.
- [ ] 3.2 Run affected Rust/frontend tests, typecheck, formatting, Clippy, OpenSpec strict validation, runtime spine/e2e checks, and diff hygiene; record evidence for every task.
