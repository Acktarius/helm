# Test evidence

## Task 3.2 — full verification

Fresh verification run on 2026-08-16 from the repository root unless the
command changes directory explicitly.

- `npm run generate:api && npm run typecheck` in
  `apps/helm-desktop/frontend` — exit 0. The generated API file matched the
  checked-in file; TypeScript reported no errors.
- `npm test` in `apps/helm-desktop/frontend` — exit 0. Vitest: 103 files and
  968 tests passed. All 53 gated contrast checks and the row-motion check
  passed. The report also retains one explicitly ungated, pre-existing dark
  inactive-cursor contrast reading below its informational floor.
- `cargo test --workspace` — exit 0. Every workspace unit, integration,
  product-loop, soak, provider-conformance, and doc-test group passed; five
  `helm-platform` doc examples remained intentionally ignored.
- `cargo test -p helm-cli --test hotlist_persistence` — exit 0. Four tests
  passed, including separate-process persistence, ordered query/navigation,
  default-path use, typed load/save failure, and unrelated-command isolation.
- `cargo fmt --all -- --check` — exit 0.
- `cargo clippy --workspace --all-targets -- -D warnings` — exit 0.
- `openspec validate persist-hotlist --strict` — exit 0; the change is valid.
- `forge spine check` — exit 0 with `ok: true` and no problems.
- `forge e2e check` initially exited 1 because `e2e-results.json` did not yet
  exist. This was an expected missing-run prerequisite, not a product or test
  failure.
- `forge e2e run` — exit 0 and wrote a green result. Its four declared steps
  passed: the four-test CLI proof; frontend production build (116 modules);
  exact `helm-desktop` release build with `e2e-testing`; and one real WebKit
  test that added a folder, stopped and restarted the native process with the
  same isolated store, restored the exact entry, and navigated through it.
- `forge e2e check` after the run — exit 0 with `ok: true` and no problems.
- `git diff --check` — exit 0 before this evidence file was added and again
  after it was added.
- Cleanup check — no repository-root `node_modules`, Playwright socket, or
  Helm desktop process remained. The fixture created by this verification run
  was moved to the desktop trash and is recoverable.

## Runtime wiring audit

- Core persistence is owned by `HotlistStore`; `Workspace::attach_hotlist_store`
  loads it and `hotlist.add` writes through it before replacing live state.
- The CLI workspace loop resolves `--hotlist-store` or the platform default,
  attaches it, and serves `Query::Hotlist`; unrelated one-shot commands do not
  open the store.
- Desktop startup resolves `HELM_HOTLIST_FILE` or the platform default after
  constructing the workspace, attaches it, and keeps a non-fatal diagnostic
  when load fails. The overlay uses the shared execute/query bridge.
- TUI startup resolves and attaches the same store policy and keeps its load
  diagnostic while browse remains available.

No verification blocker remains.
