## 1. Confirm all shared foundations

- [x] 1.1 Confirm workspace-network-connections is completed and synced, transitively browser/shell/operations; reconcile final route, attempt and job-observation deltas before implementation.
- [x] 1.2 Inventory existing SFTP retry ownership and transfer-resume guarantees, startup ordering and remote/local collision guards; add failing held-fixture tests for local readiness, stale remote actions and intentional disconnect.
- [x] 1.3 Map N13–N14 plus startup, deliberate-disconnect, denied/missing-folder and exhausted-job variants to existing harness controls; preserve provider-specific claims.

## 2. Preserve unavailable remote routes

- [x] 2.1 Add core Unavailable state with endpoint/relative path, cause and bounded last-loaded context; disable stale file actions and distinguish no-cache restart from cached interruption.
- [x] 2.2 Retain remote intent in the predecessor's session schema without persisting rows, EntryIds or secrets; test restart, legacy unresolved SFTP identity and no guessed endpoint mapping.
- [x] 2.3 Resolve remote descriptors before former mount paths; prove missing SFTP and SMB providers cannot fall through to same-path local data or rebind unrelated basenames.
- [x] 2.4 Implement exact endpoint/folder recovery and generation-guarded rebind; test missing/denied folder actions, explicit Home and late reconnect after tab movement or close.
- [x] 2.5 Keep deliberate disconnect unavailable until explicit connect or a later opted-in startup; preserve Forget and busy-disconnect rules from the connections slice.

## 3. Make startup and provider recovery observable

- [x] 3.1 Separate local/catalogue readiness from remote live-listing readiness; schedule silent opted-in attempts through the coordinator and prove local commands finish while fake remote work remains held.
- [x] 3.2 Retain SMB short silent waits, skip-if-listed, Location-wins and opt-out; expose actionable missing-credential/trust outcomes without startup modal prompts.
- [x] 3.3 Instrument the existing SFTP retry handle with bounded stage/generation and next-retry observations; prove non-disconnect errors do not retry and there is no second UI or core retry scheduler.
- [x] 3.4 Implement Stop retrying by attempt ID with affected-job disclosure and typed waiter outcomes; test shared consumers, job-scoped Cancel, exhausted retry and late completion.
- [x] 3.5 Link provider waiting to authoritative operation observations without changing journals, write cleanup, Undo or byte-exact SFTP resume; test metrics and terminal jobs remaining terminal after reconnect.

## 4. Expose and prove the shared contract

- [ ] 4.1 Add bounded recovery/restore snapshots and addressed controls with default-64/max-128 affected-reference windows, count-only and oversize errors; preserve catalogue/listing bounds and secret redaction.
- [ ] 4.2 Update API schemas, generated bindings, CLI/TUI/desktop exhaustive route/job consumers and compatibility notes for the changed startup/restore behavior.
- [ ] 4.3 Extend actual CLI entry-point tests for flushed/reopened remote intent, local collision refusal, local readiness, explicit remount and stop/stale outcomes; assert real route and job effects.
- [ ] 4.4 Run the existing SFTP fixture through interrupted transfer and verify exact destination bytes, final outcome, retry ownership and artifact cleanup; do not infer equivalent SMB offset resume.

## 5. Build pane, startup and operation recovery views

- [ ] 5.1 Render N13 retry and N14 unavailable states with retained breadcrumbs, stale-context labels, truthful capacity and cause-specific actions; preserve sibling pane usability and keyboard focus.
- [ ] 5.2 Add one dismissible startup count summary with per-record reasons/actions in Saved connections and retained General diagnostics; keep shell config-path ownership and core recovery decisions distinct.
- [ ] 5.3 Connect operation bands/queue/details to actual Waiting/failed/attention states and addressed retry/location controls; distinguish shared Stop retrying from per-job Cancel.
- [ ] 5.4 Adapt narrow splits, both desktop sizes, long remote paths, Daylight/Night/Dark/System, enlarged text and reduced motion; prevent status updates from shifting focused actions.

## 6. Verify the complete networking journey and finish

- [ ] 6.1 Run affected VFS/ops/core/platform/API/CLI/TUI and frontend tests, scoped Clippy and formatting; preserve existing write-safety regressions and omit unrequested soak targets.
- [ ] 6.2 Exercise N13–N14 and startup/disconnect/denied/failed-restore/job variants through the existing native harness, asserting real provider/route/job outcomes and local responsiveness.
- [ ] 6.3 Walk the complete N01–N22 flow across all three changes; record actual e2e results, visual comparison and platform limits under design/workspace-refresh/evidence/workspace-network-recovery/ before accepting goldens.
- [ ] 6.4 Update user-guide, running-helm, core-guide, networking-plan, session/CLI/API documentation and support wording for unavailable restore, startup ordering, Stop and provider-specific recovery limits.
- [ ] 6.5 Update PLAN/NETWORKING/mockup coverage, roadmap and AGENT-INDEX to actual implementation status; preserve historical shipped networking scope and update dependency/archive links.
- [ ] 6.6 Review and resolve findings, commit, then archive only after required tests and product loops pass; use archive-to-adr to amend ADR-0091 startup ordering/remote fallback and commit the archive.
