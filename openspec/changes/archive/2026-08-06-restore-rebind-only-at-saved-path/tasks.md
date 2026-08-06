## 1. Prove the defect

- [x] 1.1 Write a failing test for the failed-open route: a snapshot tab whose path cannot be opened, falling back to a safe root that **contains an entry with the saved cursor name**, asserting the restored tab has no cursor. The collision is what makes the test discriminating — without it the rebind would find nothing anyway and the test would pass against the defect. Verify RED shows the cursor landing on the colliding entry
- [x] 1.2 Write the same for the unparseable-path route (empty or malformed saved path), which reaches the safe root without any open being attempted. This is the case a guard phrased as "did we open the path we preferred?" lets through
- [x] 1.3 Cover the selection alongside the cursor in at least one of them — the same names are applied to both

## 2. Rebind only at the saved path

- [x] 2.1 Guard the pending rebind so it is recorded only when the tab opened the directory the names were saved for, covering both routes from group 1. Derive the condition from "the saved path parsed and opened", not from comparing the resulting path against the preferred one
- [x] 2.2 Confirm the tab that *did* open its saved path still rebinds exactly as before — the existing restore tests must stay green without modification, and if any needs changing, say why rather than changing it

## 3. Keep the neighbours honest

- [x] 3.1 Confirm history seeding, saved sort and hidden-entry visibility are unaffected and still applied on the fallback branch; record why each is correct to keep (they are paths and view preferences, not entry identity)
- [x] 3.2 Check no doc or comment claims the rebind is unconditional — including `Tab::set_pending_rebind` / `try_rebind_pending`, the restore closure, and ADR-0054's description of basename restore. This area has needed several corrections for docs that outran or lagged the code; leave none behind

## 4. Verification and closeout

- [x] 4.1 `cargo test --workspace`, `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -D warnings`; confirm the `helm-api` snapshot is untouched
- [x] 4.2 Resolve finding **F66** with evidence
