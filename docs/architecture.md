# Helm architecture

> **Helm** is a cross-platform dual-pane file manager: keyboard-first, headless core,
> swappable frontends. This document is the **conceptual architecture** for agents.
>
> **Authoritative founding detail** (principles P1–P4, budgets, keymap, reliability,
> roadmap): [ARCHITECTURE.md](ARCHITECTURE.md).
> **Repository layout / commands:** [monorepo.md](monorepo.md).
> **Locked tech choices:** [tech-stack.md](tech-stack.md).
> **Decision process:** [decisions.md](decisions.md) · ADRs under [adr/](adr/).

---

## 1. Architecture at a glance

| Piece | Role | Stack |
| ----- | ---- | ----- |
| **Core** (`crates/helm-core` + `helm-vfs` / `helm-ops` / `helm-platform`) | Product logic: session, listing, ops, keymaps, OS integration | Rust |
| **API** (`crates/helm-api`) | Versioned commands, queries, events (serde + schema) | Rust |
| **CLI** (`apps/helm-cli`) | Headless client — tests, benches, scripting | Rust |
| **Desktop** (`apps/helm-desktop`) | First shipping UI | Tauri 2 + SolidJS + TypeScript |
| **TUI** (`apps/helm-tui`) | Second frontend (ssh/servers) | ratatui (in-process core) |
| **Testkit** (`crates/helm-testkit`) | Fake VFS, fault injection, fixtures | Rust |

**Core is the single source of truth.** Frontends render state, forward input, and own
presentation only. Everything a user can do is a **named command** in core; keymaps and
menus are just ways to invoke the registry.

**Rule:** authorization of filesystem effects, selection semantics, sort/filter, and
operation queue policy live in **core**. Clients never invent product rules the core
doesn’t enforce.

---

## 2. Founding principles (summary)

| ID | Name | One-liner |
| -- | ---- | --------- |
| **P1** | Performance is foundation | Budgets in CI; heavy paths in Rust; windowed listings only over IPC |
| **P2** | Headless backend, swappable frontend | `helm-cli` proves every feature; API is the boundary |
| **P3** | TC keybindings by default | Deviations documented; bindings are data → command IDs |
| **P4** | Nothing regresses | `helm-testkit`, failed-first bug tests, coverage gates, no panics in core |

Full consequences and numbers: [ARCHITECTURE.md](ARCHITECTURE.md) §§2–3, §7–8.

---

## 3. Layering

```
helm-desktop / helm-tui / helm-cli
        │
        ▼
   helm-api  (commands · queries · events)
        │
        ▼
   helm-core  (session, listing engine, command registry, keymaps)
        │
   ┌────┴────┐
   ▼         ▼
helm-vfs   helm-ops
   │
   ▼
helm-platform   (OS-only: mounts, trash, elevation, …)
```

**Dependency rule:** `helm-api` depends on nothing internal. Core never depends on Tauri
or UI crates. Frontends speak `helm-api` (in-process or IPC) — not core internals.

---

## 4. VFS and listing

- **`VfsProvider`** — one trait, many providers (local, archives, later remotes).
- **`VPath`** — virtual paths that can cross provider mounts (e.g. enter a zip as a directory).
- **Listings are streams** — partial results on slow providers.
- **Capabilities, not LCD** — providers declare what they support; core/UI adapt.
- **Listing engine** (in core) owns enumerate/sort/filter; frontends call
  `query_window` for a bounded page only.

Touch VFS/listing with [ARCHITECTURE.md](ARCHITECTURE.md) §5.2–5.3 and the
`vfs-provider` / `listing-engine` OpenSpec capabilities open. For the working
API — opening a session, sort/filter/watch semantics, and the test harness —
see [core-guide.md](core-guide.md).

---

## 5. Operation engine

File operations are **queued jobs** (copy/move/delete/pack/…): cancellable, pausable,
conflict-aware, crash-safe. All go through VFS so archive↔disk↔remote share one path.
Fast paths (rename, reflink, `copy_file_range`) are provider-negotiated optimizations.

See [ARCHITECTURE.md](ARCHITECTURE.md) §5.4 and `helm-ops`.

---

## 6. Frontend API (P2 boundary)

Defined as types in `helm-api`:

- **Commands** — `execute(command_id, args)`
- **Queries** — bounded reads (`query_window`, session, job status)
- **Events** — invalidations, progress, toasts/errors

Rules: versioned; no unbounded listings; transport-agnostic; **definition of done** =
exercisable via `helm-cli` with tests. Schema snapshots guard breaking changes
(ADR-0002).

**Topologies:** in-process today; **remote core over SSH stdio** (`helm serve --stdio`)
is a committed post-MVP topology ([ADR-0004](adr/0004-remote-core-topology-ssh-stdio.md))
— distinct from remote VFS providers, which mount a remote filesystem into a *local*
core. Standing rule: every `helm-api` addition must answer *"could this call cross a
socket?"* — no handles, no shared memory, no same-process callbacks; events stay
invalidation-shaped and resumable. Caveats (WAN input latency, reconnect semantics,
version skew) in the ADR.

---

## 7. Keybindings

Default map is Total Commander–compatible (P3). Deviations are rare and tabulated in
[ARCHITECTURE.md](ARCHITECTURE.md) §7.2. Keymaps are data; `helm-tui` uses a
terminal-safe **variant** over the same command IDs. Command palette (`Ctrl+P`) is the
discoverability backbone.

---

## 8. Testing & reliability (summary)

| Layer | Role |
| ----- | ---- |
| `helm-testkit` / `FakeVfs` | Deterministic core tests + fault injection |
| `cargo test` / `proptest` / `insta` | Unit, property, API snapshots |
| `helm-cli` integration | Product wiring without UI |
| Criterion + budgets | P1 regression |
| Playwright (later) | Desktop presentation only |
| Clippy no-panic + coverage gates | P4 floors |

Full taxonomy and CI structure: [ARCHITECTURE.md](ARCHITECTURE.md) §8.

---

## 9. TL;DR

- **One monorepo, one Cargo workspace:** core crates + CLI + desktop + TUI + testkit.
- **Core owns product logic;** frontends are thin clients over a versioned API.
- **VFS + windowed listing** keep performance and IPC honest.
- **Ops are queued jobs** through VFS; crash-safety is tested.
- **TC keymap by default;** bindings → command IDs.
- **Specs in OpenSpec, decisions in `docs/decisions.md` / `docs/adr/`, founding truth in
  `ARCHITECTURE.md`.**
