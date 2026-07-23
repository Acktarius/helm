# Design — Phase 0 Bedrock tracer bullet

## Context

Approved brainstorm: `.forge/sessions/20260723T192203Z-phase-0-bedrock-c9ee08/brainstorm/`.
Governing docs: `docs/ARCHITECTURE.md` (P1–P4, §5.1 layout, §5.2 VFS, §6 API, §8 testing), `docs/MVP-PLAN.md` Phase 0.

## Decisions

### D1 — Tracer-bullet first change (not all-of-Phase-0)

**Choice:** One vertical slice proving the spine. Heavy Phase-0 breadth is named follow-ons.

**Alternatives rejected:** (B) entire Phase 0 in one unreviewable diff; (C) fully decomposed scaffolding without an e2e proof.

### D2 — Git/CI: init + author, no remote

Author `.github/workflows/ci.yml` and verify locally. No GitHub remote, push, or commit unless the user explicitly asks (Forge guardrail).

### D3 — Full crate layout now; hot path real, others shells

All §5.1 crates exist so `cargo build --workspace` is green. Hot path (`api`/`core`/`vfs`/`testkit`/`cli`) has real logic; `ops`/`platform`/`desktop`/`tui` are typed skeletons / empty shells.

### D4 — Fake provider behind `dev-fixtures`

`helm-cli` feature `dev-fixtures` (default in Phase 0) links `helm-testkit` for `--provider fake`. Dropped from defaults once a real local provider lands (Phase 1). Wiring `cli → api → core → vfs` is permanent.

### D5 — API schema guard = schemars + insta

Committed `.snap` of public API JSON Schema; CI fails on silent shape drift.

### D6 — No-panic via workspace Clippy

`unwrap_used` / `expect_used` / `panic` = deny on core crates (`helm-core`, `helm-vfs`, `helm-ops`); allowed under `#[cfg(test)]`. Unsupported VFS ops return `VfsError::Unsupported`, never panic.

### D7 — Bounded listings only

`Query::ListWindow { path, offset, len }` → `WindowResult { rows, total }` with `rows.len() ≤ len`. No unbounded list API.

### D8 — Deferred breadth

Criterion / 100k generator / full fault matrix → follow-on changes. One fault hook ships here to prove typed-error propagation.

### D9 — Real spine + e2e

Not `notApplicable`. Product loop: build CLI → run `helm-cli ls --fixture …` → assert printed rows match fixture.

## Data flow

```
helm-cli ls --provider fake --fixture <toml> [--offset N] [--len M]
      │
      ▼ helm-api   Query::ListWindow → WindowResult (bounded)
      ▼ helm-core  enumerate provider → in-memory table → windowed read, stable order
      ▼ helm-vfs   VfsProvider::list / metadata / capabilities
      ▼ helm-testkit::FakeVfs   tree from TOML
      ▲ WindowResult → CLI prints rows
```

## Stable order (Phase 0)

Directories first, then files; lexicographic by name within each group. Full sort/filter is Phase 1.

## Coverage gate scoping

Gate `helm-core` / `helm-vfs` / `helm-ops` ≥ 90% and `helm-platform` ≥ 80% per ARCHITECTURE §8.4. CI enforces these **per package** via `cargo llvm-cov -p <crate> --fail-under-lines …` (not a workspace average), so empty crates cannot dilute floors.

### Temporary exemptions (Phase 0)

| Target | Status | Rationale |
|--------|--------|-----------|
| `helm-core`, `helm-vfs` | **Gated ≥ 90%** | Real listing / VFS logic |
| `helm-ops` | **Gated ≥ 90%** | Skeleton + typed `OpsError` only; gate stays honest — do not pad with assertion-free tests when logic lands |
| `helm-platform` | **Gated ≥ 80%** | Near-empty OS shell; keeps the §8.4 floor without inventing fake platform paths |
| `apps/helm-desktop`, `apps/helm-tui` | **Exempt** | Empty `main` shells (no Tauri/ratatui). Excluded from llvm-cov gates until they gain UI logic |
| `helm-api`, `helm-testkit`, `helm-cli` | **Not gated in Phase 0 CI** | Covered by unit/integration/snapshot tests; add floors when they become reliability-critical |

**Anti-padding rule:** exemptions and scoped gates exist so we never greenwash coverage with assertion-free tests. A PR that adds empty `#[test]` bodies solely to raise llvm-cov fails review (ARCHITECTURE §8.4).

## Risks

| Risk | Mitigation |
|------|------------|
| Skeleton coverage gaming | Scope llvm-cov to crates with real logic; note exemptions for empty shells |
| Windows path / CRLF | ASCII fixtures; normalize paths and output in assertions |
| schemars/insta OS drift | Pin versions in workspace; commit snap once, CI-diff |
| Stubbed CLI that ignores core | E2E asserts domain rows; tests fail on no-op handler |
