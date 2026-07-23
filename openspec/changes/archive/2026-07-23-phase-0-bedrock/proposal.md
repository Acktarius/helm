# Phase 0 Bedrock — tracer-bullet vertical slice

## Why

Helm has architecture and an MVP plan, but no Cargo workspace yet. Every later phase depends on honest bedrock: the monorepo layout, the P2 API boundary, the VFS trait, a `FakeVfs` harness seed, no-panic lints, CI on three OSes, and a real end-to-end proof that `helm-cli` can drive core through the API. Without that spine, feature work would invent scaffolding ad hoc and the founding principles would stay aspirational.

## What Changes

- Scaffold the full Cargo workspace per ARCHITECTURE §5.1: `helm-api`, `helm-core`, `helm-vfs`, `helm-ops`, `helm-platform`, `helm-testkit`, `apps/helm-cli`, plus empty shells for `helm-desktop` / `helm-tui`.
- Implement a **tracer-bullet** path: `helm-cli ls --provider fake --fixture <toml>` → `Query::ListWindow` → listing engine → `FakeVfs`, printing a bounded window of rows.
- `helm-api` v0: serde + schemars Command/Query/Event types; bounded `ListWindow`; committed JSON Schema snapshot (`insta`).
- `helm-vfs`: `VfsProvider` trait (full method set), `VPath`, typed `VfsError::Unsupported` (no panics).
- `helm-testkit` v0: `FakeVfs`, builder + TOML fixture loader, one fault-injection hook with propagation test.
- `helm-core`: minimal listing engine (enumerate → stable order → `query_window`).
- Workspace no-panic Clippy lints; `.github/workflows/ci.yml` matrix (Linux/Windows/macOS) with fmt/clippy/test/coverage gate; local `git init` + `.gitignore` (no remote/push/commit without explicit ask).
- Forge spine + executable `e2e.json` for the product loop; `forge e2e run` green is the integrity gate.

## Capabilities

### New Capabilities

- `cargo-workspace`: monorepo Cargo workspace per ARCHITECTURE §5.1, including skeleton crates and empty frontend shells.
- `frontend-api`: versioned Command/Query/Event contract with bounded `ListWindow` and schema snapshot guard.
- `vfs-provider`: `VfsProvider` trait, `VPath`, capabilities, and typed unsupported errors (no panics).
- `fake-vfs-harness`: `FakeVfs`, TOML fixtures, builder, and one fault-injection hook.
- `listing-engine`: core enumerate → stable order → windowed `query_window`.
- `helm-cli-ls`: production `helm-cli ls` wiring through api→core→vfs with `dev-fixtures` fake provider.
- `ci-reliability`: no-panic Clippy set, 3-OS CI workflow, coverage gate, Forge spine + e2e product loop.

## Decision record

This change is recorded as ADR-0001 (`docs/adr/0001-tracer-bullet-phase0-spine.md`), ADR-0002 (`docs/adr/0002-bounded-api-list-window.md`), and ADR-0003 (`docs/adr/0003-dev-fixtures-fake-provider.md`).

## Impact

- **Creates** the monorepo and the permanent `cli → api → core → vfs` wiring; only the provider is fake.
- **Defers** Criterion bench harness, 100k fixture generator, and full fault matrix to named follow-ons (`phase-0-bench-harness`, `phase-0-fixture-library`, `phase-0-fault-matrix`).
- **Risks:** coverage gates on near-empty skeleton crates; Windows path/line-ending quirks for fixtures (mitigate with ASCII fixtures + normalized assertions).
- **Out of scope:** real local provider, UI, ops engine, GitHub remote/push, Criterion budgets.
