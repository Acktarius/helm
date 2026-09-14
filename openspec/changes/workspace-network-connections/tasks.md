## 1. Confirm the browser base and acceptance map

- [x] 1.1 Confirm workspace-network-browser is completed and synced, including shell/operations predecessors; reconcile endpoint identity, routes, file guards and session schema before applying these deltas.
- [x] 1.2 Inventory existing provider cancellation, credential/trust ordering, OS helper bounds and saved TOML examples; add failing regressions for rename identity, stale completion, keychain consent and post-connect save failure.
- [x] 1.3 Map N06–N12/N15–N16/N18/N20–N21 plus N19 integration to command-backed acceptance; identify existing fixture controls and keep any missing new infrastructure explicit.

## 2. Give saved records stable identity

- [x] 2.1 Add opaque persisted record IDs and versioned store reads/writes; preserve legacy fields, endpoint/account identity, credential keys and startup preferences through atomic migration and pre-migration backup.
- [x] 2.2 Add explicit create/update/rename/delete by ID with unique-name collision refusal; retain legacy nickname upsert/lookup semantics without changing IDs and test deliberate endpoint aliases.
- [x] 2.3 Prove legacy and new store restart, interrupted migration, malformed/unknown schemas and duplicate IDs; update examples and document backup-based downgrade without silent data loss.

## 3. Coordinate connection work in core

- [x] 3.1 Implement one attempt lifecycle with typed stages, stable IDs and generation; admit at most 32 pending attempts/32 subscribers each and retain at most 128 terminal outcomes with bounded queries.
- [x] 3.2 Run provider/OS work outside the workspace lock and reconcile short state updates; retain existing SFTP and SMB timeout policies and prove a held remote leaves local commands usable.
- [x] 3.3 Coalesce only matching endpoint/account/auth/action work, serialize incompatible endpoint mutations and retain separate subscriber pane intent, save intent and secret-storage consent.
- [x] 3.4 Implement addressed cancellation and OS Stop waiting, last-subscriber cleanup and deadline outcomes; test cancelled/closed/navigated targets and late mount catalogue reconciliation without navigation theft.
- [x] 3.5 Separate connect, open, shortcut save and optional keychain outcomes; test retrying only the failed step, denied folder without reauthentication, and network-free Save only.
- [x] 3.6 Route legacy synchronous connect/open commands through the same coordinator; test exact SMB share/mount choice, skip-if-listed, Location-wins after child failure and active-job disconnect refusal.

## 4. Expose contracts and prove product effects

- [x] 4.1 Add saved-ID and attempt commands/queries/events, typed Busy/bounds/stale errors and resynchronization snapshots; redact secrets and sanitize server/error display text.
- [x] 4.2 Update API schemas, TypeScript generation, command registry and all CLI/desktop/TUI consumers together; document legacy compatibility and any unavoidable wire version change.
- [x] 4.3 Extend CLI entry-point tests for rename/restart, held/cancelled attempts, exact mounted marker and unchanged sibling pane; assert store/keychain outcomes after injected post-connect failures and all resource caps.

## 5. Unify setup, trust and saved management

- [ ] 5.1 Build one address-first SMB/SFTP editor with protocol drafts, visible SFTP Port/Start folder, explicit target pane and validation before dispatch; remove empty Advanced and reject credential-bearing addresses.
- [ ] 5.2 Wire unknown-host verification with the full real algorithm/fingerprint before credential use, changed-key refusal and one active modal step; test Escape/close and focus return without stacked traps.
- [ ] 5.3 Add missing/rejected credential entry with unchecked Remember password, store only after successful authentication and clear drafts on close; prove declining storage still connects.
- [ ] 5.4 Present connecting/OS-wait/mount-choice and distinct connection/open/save failures; implement Save only confirmation, Retry save and Continue without saving without duplicate network work.
- [ ] 5.5 Replace the saved manager with list/detail, explicit Save changes/Cancel, dirty-edit protection, stable-ID rename and confirmed Forget; verify Forget leaves files, mounts and credentials intact.
- [ ] 5.6 Wire exact-mount Disconnect and busy refusal to affected tabs/jobs and the existing queue; keep keyboard action focus stable after row changes and route all entry points through the shared editor.
- [ ] 5.7 Apply semantic themes, narrow layouts, long names, enlarged text and reduced motion; remove superseded setup controllers only after all menu/palette/startup consumers have been checked.

## 6. Verify, document and finish

- [ ] 6.1 Run affected core/platform/VFS/API/CLI/TUI and frontend suites, scoped Clippy and formatting; preserve existing host-key, credential redaction and SMB mount tests without unrequested soaks.
- [ ] 6.2 Use the existing native harness for this slice's N-state map, keyboard/dirty-edit flows and real connection/save side effects at both desktop sizes; report platform-runtime limits explicitly.
- [ ] 6.3 Record actual e2e outcome and visual comparison under design/workspace-refresh/evidence/workspace-network-connections/; resolve image corrections and material differences before accepting goldens.
- [ ] 6.4 Update user-guide, running-helm, core-guide, connections.example.toml/schema, CLI/API documentation and support limits for attempts, IDs, credential consent and OS Stop waiting.
- [ ] 6.5 Update PLAN/NETWORKING/mockup coverage and AGENT-INDEX with actual status; reconcile the recovery slice with landed attempt/store contracts and update dependency/archive links.
- [ ] 6.6 Review and resolve findings, commit, then archive only after required tests and product loops pass; run archive-to-adr judgment for saved identity and attempt ownership and commit the archive.
