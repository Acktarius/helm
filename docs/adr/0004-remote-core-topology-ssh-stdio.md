# 0004. Remote core over SSH stdio is a supported future topology

- **Status**: Accepted
- **Date**: 2026-07-26
- **Area**: helm-api / deployment topology
- **Related**: [ARCHITECTURE.md](../ARCHITECTURE.md) §6.1, [MVP-PLAN.md](../MVP-PLAN.md) §3 & §6, ADR-0002

## Context

Helm's core is headless behind a transport-agnostic, versioned API (P2), with bounded
payloads (ADR-0002). That contract is exactly what a network transport needs — which
raises the question of whether frontends should be able to connect to a core running on
a *different machine* (a headless NAS or server), and if so, when to build it and how
to avoid accidentally foreclosing it in the meantime. The idea is easily conflated with
remote VFS providers (SFTP/SMB, MVP Phase 5), which solve a different problem.

## Decision

Remote core is a **supported future deployment topology**: a `helm serve --stdio` mode
that speaks the frontend API over stdin/stdout, launched as `ssh host helm serve` (the
VS Code Remote / rust-analyzer pattern). SSH supplies auth, encryption, and connection
lifecycle; Helm opens no ports and implements no TLS. The build is **post-MVP**; the
standing MVP-era obligation is only to keep the API **socket-clean** — every `helm-api`
addition is reviewed with *"could this call cross a socket?"* (no handles, no shared
memory, no same-process callbacks; events stay invalidation-shaped and resumable).

Remote core and remote VFS providers are **complementary, not competing**, and no
single mechanism should be made to do both jobs.

## Alternatives considered

- **Remote VFS providers only (SFTP/SMB)** — rejected as the sole answer: a copy
  between two directories on the server would ship every byte through the client and
  back, and the op queue would die with the client. Providers remain the right answer
  for *mixed* panes (local ↔ remote).
- **A network server with its own port/auth/TLS** — rejected: reimplements what SSH
  already provides, and adds an attack surface for zero user benefit.
- **Build it during MVP** — rejected: the TUI already covers the headless box over
  plain ssh; the payoff is specifically the local *GUI* experience, which needs a
  solid desktop app first.
- **Chosen — SSH-stdio serve mode post-MVP, socket-cleanliness rule now** — near-zero
  present cost, full option value preserved.

## Consequences

### Positive

- Local native GUI managing a headless box, with server-side ops that never transit
  the network — genuinely differentiating; almost no file manager does it well.
- `helm-cli` already proves every feature headless, so the serve mode is mostly
  transport plumbing when its time comes.

### Negative (the caveats — read before building)

- **Both panes go remote.** A fully remote core cannot show a local pane; mixed
  local/remote panes are the *provider* model. Users will want both; docs and UI must
  keep the two stories distinct.
- **Latency reshapes input handling.** Keymap resolution in-core means 2×RTT per
  keystroke over a WAN. Keymap *data* must ship to the client so key→command
  resolution and incremental-search input are client-local against the current
  window. This is a presentation concern — product rules stay in core — but the line
  must be drawn consciously.
- **Events can drop.** In-process streams can't disconnect; SSH sessions can. Events
  must remain invalidation-shaped and resumable; no event may ever become
  load-bearing state transfer. Reconnect/resync semantics become part of the API
  contract.
- **Version skew becomes real.** A v1.4 GUI will meet a v1.2 core. The ADR-0002
  schema snapshots and API versioning shift from discipline to hard requirement.

### Neutral

- The TUI is unaffected — it already delivers the headless-box story over plain ssh,
  in-process on the server.
- The rule this ADR imposes on MVP work is a review question, not code.

## References

- No OpenSpec archive — decision from design discussion, 2026-07-26.
- [ARCHITECTURE.md](../ARCHITECTURE.md) §6.1 (topologies), §10 decision 12
- [MVP-PLAN.md](../MVP-PLAN.md) §3 (remote design notes), §4 R8, §6 (post-MVP)
