# Helm repository layout

> Where code lives, how the Cargo workspace relates, and day-to-day commands. Companion
> to [architecture-map.md](architecture-map.md) (conceptual architecture) and
> [ARCHITECTURE.md](ARCHITECTURE.md) (founding principles).
>
> Unlike some multi-package Node trees, **Helm is a real monorepo**: one git repo, one
> Cargo workspace, atomic API evolution across core and frontends.

---

## 1. Workspace monorepo

```
helm/
├── docs/                      ← architecture, MVP plan, ADRs, agent index
│   └── adr/
├── crates/
│   ├── helm-api               ← frontend API types (commands, queries, events)
│   ├── helm-core              ← session, commands, listing, keymaps, config
│   ├── helm-vfs               ← VfsProvider + providers
│   ├── helm-ops               ← operation engine
│   ├── helm-platform          ← OS-specific integration
│   └── helm-testkit           ← FakeVfs, fault injection, fixtures
├── apps/
│   ├── helm-cli               ← headless client (tests, benches, scripting)
│   ├── helm-desktop           ← Tauri + SolidJS (scaffold → first UI)
│   └── helm-tui               ← ratatui terminal frontend (scaffold → second UI)
├── fixtures/                  ← shared fixture data (e.g. phase0 samples)
├── openspec/                  ← specs/ + changes/ (+ archive/)
├── AGENTS.md                  ← canonical agent instructions
├── Cargo.toml                 ← workspace root
├── rust-toolchain.toml
└── .github/workflows/ci.yml
```

**Why one workspace:** the frontend API evolves atomically — a core change and every
consumer adaptation land in one reviewable change; one CI pipeline enforces budgets and
coverage; `helm-testkit` and fixtures are shared without publishing ceremony. The
versioned API preserves the *option* to split a frontend later (ARCHITECTURE decision 10).

### When we'd revisit

Split a frontend into its own repo only for a concrete need (e.g. community frontend with
its own release cadence). That would be an ADR.

---

## 2. Installing and running

Requires a stable Rust toolchain (`rust-toolchain.toml`). From the **repo root**:

```bash
cargo build --workspace
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt
```

### Narrow / everyday commands

```bash
# Package-scoped tests (prefer while iterating)
cargo test -p helm-core
cargo test -p helm-vfs
cargo test -p helm-cli

# Run the headless CLI
cargo run -p helm-cli -- --help
cargo run -p helm-cli -- ls <path-or-fixture>   # as implemented

# Coverage (matches CI gates)
cargo llvm-cov -p helm-core --fail-under-lines 90 --summary-only
cargo llvm-cov -p helm-vfs --fail-under-lines 90 --summary-only
cargo llvm-cov -p helm-ops --fail-under-lines 90 --summary-only
cargo llvm-cov -p helm-platform --fail-under-lines 80 --summary-only
```

Desktop/TUI shells are scaffolds until Phase 2+; don’t invent npm/Vite workflows until
those apps land their frontend toolchains in-tree.

### CI

`.github/workflows/ci.yml` runs on Linux, Windows, and macOS: `fmt --check`, clippy
`-D warnings`, `cargo test --workspace`, and per-crate coverage gates. Empty UI shells
are intentionally exempt from coverage floors until they gain real logic.

---

## 3. Environment and secrets

- Prefer **structured config** (TOML/JSON) for keymaps, themes, defaults — see
  [../AGENTS.md](../AGENTS.md) § Configuration.
- Use **env vars** for secrets and machine-local paths when introduced; ship
  `.env.example` (or equivalent); never commit real secrets.
- **Never commit** `target/`, local credential stores, or private keys.

---

## 4. Working in this repo

- **One change = one coherent outcome.** Don’t mix unrelated crate refactors with an
  unrelated CLI feature in one commit just because they happened together.
- **Cross-cutting changes are one change.** When `helm-api` or VFS/listing semantics
  change, update core, CLI (and later desktop/TUI), tests, and snapshots together — see
  [../AGENTS.md](../AGENTS.md) § Ecosystem impact.
- **Agents commit their work; they do not push** unless the user explicitly asks. See
  [../AGENTS.md](../AGENTS.md) § Git commits and pull requests.
- **Substantial work goes through OpenSpec** before implementation — see AGENTS.md §
  OpenSpec / Forge.

---

## 5. Things to NOT do

- ✗ **Don’t add a second package manager workspace** (npm/pnpm) at the repo root without
  an ADR — when the SolidJS app lands, keep it scoped under `apps/helm-desktop` (or the
  layout decided then).
- ✗ **Don’t let frontends depend on `helm-core` internals** — speak `helm-api` only.
- ✗ **Don’t put `#[cfg(target_os)]` outside `helm-platform`.**
- ✗ **Don’t serialize unbounded listings** over the desktop IPC bridge.
- ✗ **Don’t commit secrets** or local env overlays.
- ✗ **Don’t lower coverage gates** to greenwash empty crates; exemptions are temporary
  and documented in CI.

---

## 6. TL;DR

- **One Cargo workspace monorepo:** crates under `crates/`, apps under `apps/`.
- Build/test/lint from the **root** with `cargo … --workspace` or `-p <name>`.
- **`helm-cli` is the day-1 product loop**; UI apps fill in later.
- Cross-cutting API/VFS changes update every consumer in one go.
- Substantial work flows through **OpenSpec**; decisions per [decisions.md](decisions.md).
