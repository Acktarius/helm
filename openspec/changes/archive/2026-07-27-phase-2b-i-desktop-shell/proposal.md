## Why

Helm has a complete headless core — 33 commands, tab-addressed queries, selection, sort, filter,
watch — and **no graphical frontend at all**. `apps/helm-desktop` is a two-line stub. P2 ("headless
backend, swappable frontend") is therefore asserted rather than proven: `helm-cli` exercised the
*command* surface and found five real boundary gaps in Phase 2A, but a CLI cannot exercise the
*query* surface under a render loop — windowed reads at 60 fps, the R2 IPC roundtrip budget,
event-driven invalidation.

Doing this now, before the operation engine (3A-ii), is deliberate. Phase 3B — the queue UI — is
already blocked on a shell existing. More importantly, 3A-ii's API is the most interaction-shaped
surface in the product: progress, pause/resume/cancel, and conflict resolution
(overwrite/skip/rename/apply-to-all) are all interactive by nature. Designing them with only a CLI
consumer is precisely the "core defect that calcifies around one frontend" that `MVP-PLAN.md` gives
as the reason for splitting 2A from 2B. A small version of this already happened: `helm-cli`'s write
subcommands bypass `helm-api` entirely, because there was nothing to dispatch through.

## What Changes

- **New Tauri 2 shell** in `apps/helm-desktop`, holding a real `helm_core::Workspace` in application
  state and exposing `helm-api`'s `handle_command`/`handle_query` across the IPC boundary.
- **SolidJS app skeleton** with a design-token layer. Tokens only — `MVP-PLAN.md` warns that
  retrofitting theming is misery, so the structure lands now even though polished light/dark themes
  do not.
- **Virtualized file panel** over `Query::ListWindow`, adapted from `spikes/r9-webview-fps`, which
  already solved this shape against synthetic rows and whose `Row` type mirrors `helm_api::Row`.
  The spike's fixture is replaced by live queries; its instrumentation is kept.
- **Dual panes, tabs, and the active-pane model**, addressed by opaque `TabId` per ADR-0010.
- **Keymap wiring**: the frontend forwards chords and renders; `helm-core` resolves them through the
  existing registry and keymap. No key semantics live in the frontend — that is what makes the TUI
  a data file rather than a rewrite.
- **`ListingUpdated` events drive re-query** rather than polling, keeping events invalidation-shaped
  per ADR-0010.
- **An automated acceptance run** in the spirit of the R9 harness: headless autorun, render, report
  frame times and IPC roundtrips to stdout, so the shell has a product-loop gate like every other
  phase rather than being verified by looking at it.

**Explicitly not in this change** — deferred to a 2B-ii: command palette, directory hotlist,
per-pane history UI, polished themes, full Playwright suite.

**Explicitly not in this change at all**: every write operation. F5/F6/F8 do nothing; the operation
engine is Phase 3A-ii. This slice ships a **navigator, not a file manager**, and the specs say so
rather than implying otherwise.

## Capabilities

### New Capabilities
- `desktop-shell`: the Tauri shell process — workspace ownership, the IPC command/query bridge,
  window lifecycle, and the WebKitGTK fragility workaround the R9 spike surfaced.
- `file-panel`: the virtualized dual-pane panel — windowed rendering bounded by viewport size,
  active-pane model, tabs, cursor and selection rendering, and re-query on invalidation.
- `shell-acceptance`: how the shell is proven — headless autorun, what it measures, and how the
  60 fps budget is enforced only where the hardware justifies enforcing it.

### Modified Capabilities
- `frontend-api`: additions this shell needs must stay transport-neutral and snapshot-guarded. Any
  new query or event added for the panel is held to the existing rule, and the snapshot bump is
  explicit.
- `keymap`: chord resolution is reached from a second, non-CLI frontend for the first time; the
  requirement that resolution lives in core rather than the frontend becomes testable against a UI.

## Impact

- **Crates/apps**: `apps/helm-desktop` (greenfield beyond its stub), plus a `frontend/` asset tree
  built by Vite. `helm-core`, `helm-api`, `helm-vfs` are consumed, not modified — any change forced
  in them is a finding worth surfacing, since it means the API was not in fact frontend-ready.
- **New dependencies**: Tauri 2, SolidJS, Vite, and a Node toolchain in CI for the frontend build.
  This is the first non-Rust build step in the repo and the first time CI needs Node.
- **Coverage policy**: `apps/helm-desktop` is currently coverage-exempt as an "empty shell". It stops
  being empty; the exemption needs re-stating or replacing rather than silently inherited.
- **R9 remains open and must be recorded as open.** The development machine is a VMware guest with a
  software SVGA adapter and X11 only, so any frame-rate number from it is inconclusive by
  construction (`docs/benchmarks.md` rule 0). The fps threshold is gated the way the benchmark budget
  already is: assert "renders and reports" everywhere, enforce the budget only where the hardware
  justifies it.
- **One transferable R9 finding ships with the shell**: WebKitGTK rendered *nothing* — process alive,
  window never mapped, no error — until `WEBKIT_DISABLE_DMABUF_RENDERER=1` was set. A toolkit that
  silently renders nothing reads to a user as "Helm doesn't start", so this belongs in the shell's
  startup path and its troubleshooting docs, not in a spike README.

## Decision record

This change is recorded as three ADRs:

- ADR-0017 (`docs/adr/0017-the-shell-renders-core-decides.md`) — the shell renders, core decides,
  and the bridge forwards and nothing more.
- ADR-0018 (`docs/adr/0018-frontend-types-are-generated-from-the-api-snapshot.md`) — frontend types
  are generated from the API's schema snapshot, never hand-written.
- ADR-0019 (`docs/adr/0019-a-gui-is-gated-by-driving-it.md`) — a GUI is gated by driving it, with
  timing enforced only where the host can answer.

Findings that did not become ADRs are recorded in `findings.md` alongside this proposal — notably
two open API gaps (a directory's `size` is undecidable on the wire; core's event stream cannot be
subscribed to without owning the `Workspace` exclusively).
