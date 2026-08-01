# Spikes

Throwaway prototypes that answer one question and are then deleted or superseded by an ADR.

**Not Cargo workspace members** (`exclude = ["spikes"]` in the root `Cargo.toml`). A spike may
pull heavy, short-lived dependencies — Tauri, a JS toolchain — and none of that belongs in the
product's lockfile, CI matrix, or coverage gates. `docs/tech-stack.md` §2 also forbids a second
package-manager workspace at the repo *root* without an ADR; a spike subdirectory is not the
root, and nothing here ships.

| Spike | Question it answers | Status |
| ----- | ------------------- | ------ |
| [`r9-webview-fps`](r9-webview-fps/) | Can WebKitGTK scroll a virtualized 100k-row list at 60 fps on Linux? (risk **R9**, gates Phase 2B) | **Awaiting a run on real hardware** |
| [`smb-viability`](smb-viability/) | R1: pure-Rust SMB vs libsmbclient vs assisted OS mount for MVP NAS? | **Closed — assisted mount (ADR-0038)** |

## Rules

- A spike answers a question. When it has, record the answer — an ADR if it changes a
  decision, a line in `docs/MVP-PLAN.md`'s risk table if it closes a risk — and delete the
  spike or mark it superseded.
- Spike code is **not** held to the product's standards (no coverage floor, no no-panic
  policy). It *is* held to producing a trustworthy answer: a measurement nobody can reproduce
  is worse than no measurement, because it gets cited anyway.
- Never let a spike become a dependency of shipping code.
