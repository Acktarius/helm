# 0018. Frontend types are generated from the API's schema snapshot, never hand-written

- **Status**: Accepted
- **Date**: 2026-07-27
- **Area**: apps/helm-desktop / build, helm-api
- **Related**: openspec/changes/archive/2026-07-27-phase-2b-i-desktop-shell/, ADR-0002, ADR-0010

## Context

The desktop frontend has to name `Command`, `Query`, `QueryResult`, `Row`, `WindowResult`,
`ApiError` and their relatives. Written by hand in TypeScript, those declarations are a second,
unversioned copy of the wire contract.

The failure mode is silent and slow. The Rust side changes a field; `helm-api`'s snapshot test
catches it *there*, so the change looks safely gated. The TypeScript keeps compiling against a
shape that no longer exists, and the first symptom is an `undefined` in a file panel — far from
the edit, and long after it.

`helm-api` already publishes a JSON Schema of its entire public surface, and a snapshot test
already guards it (ADR-0010's transport-neutrality gate uses the same artefact).

## Decision

Generate the frontend's types from **`crates/helm-api/src/snapshots/…​.snap`** — the exact artefact
the Rust snapshot test guards — on every `build`, `dev` and `typecheck`.

The generated file is **gitignored and never committed**. A committed copy could be stale, and a
stale copy is precisely what the generator exists to prevent; it would also dirty the working tree
on every build, against the "no test wrote into the working tree" gate.

The result is a drift trap with a wall at both ends: change the Rust API without updating the
snapshot and `cargo test` fails; change the snapshot and the frontend stops compiling until it
agrees.

## Alternatives considered

- **Hand-written TypeScript types** — rejected: a second copy of a contract, with no mechanism to
  keep them in step and a failure mode that surfaces at runtime.
- **Generate and commit the output** — rejected: a committed artefact can be stale, and reviewing
  a regenerated 326-line file adds noise to every API change.
- **Share types through a serialisation crate binding (wasm, napi)** — rejected: it would put a
  build-time dependency on the shell inside `helm-api`, and the point of ADR-0010 is that the wire
  is plain data any transport can carry, including one with no Rust on the other side.
- **Chosen — generate at build time from the snapshot, keep the output untracked.**

## Consequences

### Positive
- Proven, not asserted: renaming `active_side` in the snapshot fails the frontend build with
  `Property 'active_side' does not exist on type 'WorkspaceSnapshot'`.
- A remote frontend (ADR-0004) can use the same generator against the same artefact, since the
  schema is the contract rather than the Rust types being it.
- The API's own snapshot test gained a second consumer, which makes it harder to update carelessly.

### Negative
- The frontend build now depends on a file inside `crates/`. A restructure that moves it breaks
  the build — loudly, with a message naming the path, which is the acceptable version of this.
- Generated names follow the schema, not TypeScript taste: serde's externally-tagged enums arrive
  as `{ ListingUpdated: {...} }` unions. Idiomatic, but not what a hand-written client would look
  like.

### Neutral
- Node becomes a CI dependency. `cargo build` deliberately does **not** require it — a build script
  writes a placeholder page — so a contributor working on `helm-vfs` never installs npm. The
  placeholder is an error page naming what to run, never a stub of the app, and the acceptance run
  fails if one is ever served.

## References

- Archive: `openspec/changes/archive/2026-07-27-phase-2b-i-desktop-shell/`
- The generator: `apps/helm-desktop/frontend/scripts/generate-api-types.mjs`
- The guarded artefact: `crates/helm-api/src/snapshots/helm_api__tests__public_api_schema_snapshot.snap`
