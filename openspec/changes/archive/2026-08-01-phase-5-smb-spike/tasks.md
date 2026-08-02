## 1. Spike & ADR

- [x] 1.1 Finalize `spikes/smb-viability/NOTES.md` (crate matrix, compile-check
      note, decision) and keep crate JSON snapshots
- [x] 1.2 Add ADR-0038 (assisted OS mount for MVP Tier 3 NAS); update
      `docs/adr/README.md` and cross-link from change proposal
- [x] 1.3 Update `docs/MVP-PLAN.md` Tier 3 + R1 row to assisted-mount shipped /
      in-app SMB deferred

## 2. Specs & docs

- [x] 2.1 Ensure delta specs match assisted-network / locations / platform-drives
      requirements (this change)
- [x] 2.2 Add assisted-network mount recipes + verify path to
      `docs/running-helm.md` (Linux/macOS/Windows; contrast with SFTP)

## 3. CLI glue

- [x] 3.1 Add `helm-cli drives --kind <system|local|network>` filter
- [x] 3.2 Add `--require-network` exit-nonzero when no network entries
- [x] 3.3 Unit/integration tests for filter + require-network (fixture probe)

## 4. Product loop

- [x] 4.1 Add `openspec/changes/phase-5-smb-spike/scripts/e2e-assisted-network.sh`
      (fixture-backed locations list→open→window marker)
- [x] 4.2 Wire `e2e.json` / spine and run green product loop
- [x] 4.3 Mark tasks complete; archive change after verify/review
