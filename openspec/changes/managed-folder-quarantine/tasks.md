## 1. Apply

- [ ] 1.1 Test refusal of expired, altered and stale-config plans.
- [ ] 1.2 Test recheck at apply: folder replaced by a link, new pin, newly live process, identity change; each skipped with its reason.
- [ ] 1.3 Implement apply as queue jobs with journal and undo.

## 2. Restore and purge

- [ ] 2.1 Test and implement restore, including refusal when the destination is occupied.
- [ ] 2.2 Test and implement purge with explicit confirmation, `--trash`, and `quarantine_days` eligibility.

## 3. Recovery

- [ ] 3.1 Inject crashes before, during and after the rename with the crash-simulation harness; assert reconciliation leaves each folder in exactly one place.

## 4. Product loop

- [ ] 4.1 Through `helm-cli`, plan and apply on a root with three expired sessions, one of which gains an open file after planning; assert two are quarantined and one skipped, restore one, purge one, and assert the final disk state and reported bytes.
- [ ] 4.2 Update running-helm and the user guide.
