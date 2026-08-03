## 1. F26 — move refresh classifier

- [x] 1.1 Move `apps/helm-desktop/frontend/src/keys/refreshClass.ts` and `refreshClass.test.ts` to `apps/helm-desktop/frontend/src/refreshClass.ts` and `refreshClass.test.ts`; delete the old files
- [x] 1.2 Update `main.tsx` import to `./refreshClass`; confirm no remaining imports of `keys/refreshClass`
- [x] 1.3 Run `npm test` in `apps/helm-desktop/frontend` and confirm chord "contains no command ids" passes

## 2. F28 — rustfmt

- [ ] 2.1 Run `cargo fmt` at repo root so the eight unformatted files match rustfmt
- [ ] 2.2 Confirm `cargo fmt --check` exits 0

## 3. Close findings

- [ ] 3.1 Resolve Forge findings F26 and F28 with green `npm test` + `cargo fmt --check` evidence
