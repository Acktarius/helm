# 0111. Pointer and OS-drag behaviour is proven with real X input, not synthesised events

- **Status**: Accepted
- **Date**: 2026-09-12
- **Area**: apps/helm-desktop e2e / testing policy
- **Related**: openspec/changes/archive/2026-09-12-pane-mouse-actions/, ADR-0055, ADR-0110

## Context

ADR-0055 drives the real webview from Playwright over a default-off feature
bridge. That is enough for keyboard and DOM-level work, but not for what mouse
support actually claims. Synthesised events skip the browser defaults that make
a drag a drag, and no `page.dispatchEvent` can produce an **OS** drop from
another application — the case where Helm receives `text/uri-list` from a
foreign X client. A suite that fakes those events passes while the product is
broken, which is the failure mode this project keeps hitting.

## Decision

Behaviour that depends on real input is proven with **real X input**: XTest
motion and button events against the running desktop, on a private Xephyr
display with its own D-Bus session (no `<servicedir>`, so system file-manager
services cannot auto-activate and answer for Helm). Cross-application drops are
driven by a **real second X client** — a GTK drag source shipped as a Cargo
example, offering `text/uri-list`, built only when explicitly named and never
bundled by a normal or `e2e-testing` build.

The input helper has **no synthetic fallback**: without a display and a target
process it throws rather than quietly degrading to DOM events. Assertions are
domain outcomes — bytes and SHA-256 on disk, absence of stray paths, the
source's own drag `end` action — never success text.

When the real path genuinely cannot be driven (a disabled state that lasts under
a millisecond, a menu the window manager dismisses first), the run **records a
named skip** in its evidence JSON and the behaviour is covered at the unit
level. A skip is written down, never asserted around.

## Alternatives considered

- **Synthesised pointer/drag events** — cheap and already available; cannot
  produce browser drag defaults or any cross-application drop, so it proves the
  test harness rather than the product.
- **A mock drag source inside the app** — would exercise Helm's own code path on
  both ends of a handoff that is supposed to cross a process boundary.
- **Manual operator checks for OS drops** — real, but unrepeatable and absent
  from CI.
- **Chosen** — real XTest input plus a real foreign client, isolated so a run
  cannot touch the developer's session.

## Consequences

### Positive
- Cross-application drops, background clicks and viewport resize are proven
  against the product a user runs.
- Isolation makes runs safe to start on a working machine and keeps a stray
  system service from answering a query Helm should answer.

### Negative
- Linux/X11 only. Windows and macOS pointer behaviour has no equivalent proof.
- Slower and heavier than DOM-level tests: a run rebuilds the instrumented
  desktop and the drag-source helper.
- The harness depends on Xephyr, XTest and a GTK-capable environment.

### Neutral
- The GTK example adds no production dependency: `gtk` is already a normal
  dependency of `helm-desktop`.

## References

- Archive: openspec/changes/archive/2026-09-12-pane-mouse-actions/
- Harness: apps/helm-desktop/frontend/e2e/run-isolated-native.sh,
  apps/helm-desktop/examples/e2e_drag_source.rs
