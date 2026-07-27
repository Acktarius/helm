## Context

`helm-core` and `helm-api` are complete for navigation: 33 commands, `Query::ListWindow` bounded by
ADR-0002, chord resolution in core (ADR-0009), opaque tab addressing and invalidation-shaped events
(ADR-0010). `apps/helm-desktop` is a two-line stub, so none of that has ever been consumed by a
renderer.

`spikes/r9-webview-fps` is not a blank page. It is a working Tauri 2 + SolidJS + Vite app with a
virtualized 100k-row list, a `Row` type field-identical to `helm_api::Row`, a scripted (not manual)
scroll, and instrumentation for both open risks: frame-time percentiles for R9 and windowed IPC
roundtrips for R2. It reports to stdout so a script can scrape it, and it autoruns on
`R9_AUTORUN=1`. What it lacks is a real core behind it.

Two constraints are inherited rather than chosen. **ADR-0010** requires the IPC boundary to carry
plain data and invalidation-shaped events — the shell may not receive row payloads pushed at it.
**ADR-0002** requires every listing read to be windowed; there is no "give me the directory" call to
reach for, by design.

## Goals / Non-Goals

**Goals:**
- A Helm window that opens two panes, lists real directories, and responds to the §7.1 navigation
  and selection bindings — driven entirely through `helm-api`.
- Prove P2's *query* surface: windowed reads under a render loop, at a frame rate that can be
  measured rather than asserted.
- Resolve R2 (IPC roundtrip < 5 ms) with real data on real directories.
- Leave the shell measurable and gated, like every other phase, rather than verified by looking.
- Surface anything the API cannot express as a **finding**, not as a workaround in the frontend.

**Non-Goals:**
- Any write operation. F5/F6/F8 are inert; the engine is 3A-ii.
- Command palette, hotlist, per-pane history UI, polished themes, full Playwright — 2B-ii.
- Resolving R9. It cannot be resolved on the development machine, and this change must not pretend
  otherwise.
- Touching `helm-core`/`helm-api`/`helm-vfs`. Consumption only; a forced change there is a finding.

## Decisions

**1. The shell owns one `Workspace`; the frontend owns no state that core can hold.**
Tauri holds `Workspace` in managed state; every command and query crosses via `handle_command` /
`handle_query`. The frontend keeps only what a renderer must: scroll offset, viewport size, and the
last window it received. Cursor, selection, sort, filter, tabs and history all live in core.
*Rejected:* mirroring core state in a frontend store for snappiness — it produces two sources of
truth, and the first divergence is a selection that deletes the wrong file once 3A-ii lands.

**2. Chords go to core; the frontend has no keymap.**
The renderer serialises a key event into a chord string and asks core to resolve it, then dispatches
the resulting command id. No `switch (key)` in the frontend.
*Rejected:* handling navigation keys locally for latency — it is exactly what makes a second
frontend a rewrite instead of a data file, and P3's keymap contract is a core snapshot gate
(ADR-0009). If chord-resolution latency turns out to be visible, that is an R2 finding to fix at the
boundary, not by duplicating the keymap.

**3. Virtualization is windowed at the source, not just at the DOM.**
The panel requests only `viewport + overscan` rows via `Query::ListWindow`, and re-requests on
scroll. The DOM never holds more nodes than the window, and the IPC never carries more rows than
the DOM.
*Rejected:* fetching the directory once and virtualizing only the DOM — it would sail past the
R2 budget on a 100k directory and violate ADR-0002's reason for existing.

**4. Events invalidate; they never carry rows.**
`ListingUpdated { generation, total }` tells the panel its window is stale; the panel re-queries.
*Rejected:* pushing changed rows over the event channel — it breaks ADR-0010's transport neutrality
and re-creates the ordering problems the generation counter exists to avoid.

**5. The acceptance run is headless, scripted, and reports to stdout.**
Reuse the spike's shape: `HELM_UI_AUTORUN=1` drives a scripted scroll, measures frame times and
roundtrips, prints a machine-readable line, exits. A human deciding when to scroll is one more
variable, and comparing across machines is the entire point.
*Rejected:* a Playwright suite now — heavier, needs a browser driver in CI, and would still not
answer the frame-time question, which is what the spike already answers.

**6. The fps budget is gated by hardware, following the benchmark-multiplier precedent.**
The acceptance run **always** asserts the shell rendered, produced a full window, and stayed inside
the R2 roundtrip budget. It asserts the 60 fps frame budget only when the environment declares the
hardware can be trusted (an env var, mirroring `HELM_BENCH_MULTIPLIER` in `ci.yml`, which is
Linux-only for exactly this reason). On a software renderer the run still executes and still reports
its numbers — it simply does not redden the build with them.
*Rejected:* asserting 60 fps everywhere — it would fail on every CI runner and on this development
machine, and a gate that is always red is ignored within a week.
*Also rejected:* asserting nothing about frames — then the shell has no performance gate at all and
R9 silently stops being tracked.

**7. `WEBKIT_DISABLE_DMABUF_RENDERER` is handled in the shell, not left to the user.**
The R9 spike found WebKitGTK rendering nothing at all — process alive, window never mapped, no error
— until that variable was set. The shell sets it on Linux at startup unless the user has already set
it, and says so in the troubleshooting docs.
*Rejected:* documenting it only — a toolkit that silently renders nothing reads as "Helm doesn't
start", and the failure has no error message to search for.

**8. The Vite build is a real build step, wired into `cargo` via Tauri.**
CI gains Node. The built assets are produced by `tauri build`'s `beforeBuildCommand`, so there is one
command to build the app and no checked-in bundle.
*Rejected:* checking in built assets to avoid Node in CI — a stale bundle that disagrees with source
is a debugging trap, and the repo already refuses that class of shortcut.

## Risks / Trade-offs

- [**R9 stays open, and this change ships a shell on top of it**] → Recorded, not hidden: the
  proposal, the `shell-acceptance` capability and `MVP-PLAN.md`'s R9 row all state that no frame-rate
  number from the development machine means anything. The escape hatch remains what it always was and
  stays cheap because of P2 — the same SolidJS app in a different shell on Linux only, an ADR per
  `tech-stack.md` §4. Building the frontend against `helm-api` rather than against Tauri specifics is
  what keeps that hatch open, so the IPC bridge is deliberately thin and isolated.
- [**The API turns out not to be frontend-ready**] → That is the change's most valuable possible
  outcome and must not be smoothed over. Any gap gets recorded as a finding and, if it needs an API
  addition, that addition is held to `frontend-api`'s transport-neutrality requirement and its
  snapshot gate. Phase 2A found five such gaps via the CLI; finding more here is success.
- [**Frame timing is inherently flaky as a gate**] → Mitigated by the same reasoning `AGENTS.md`
  already applies: assert work, not wall-clock, everywhere it is possible. The always-on assertions
  are structural (rendered, full window, roundtrip count); the timing assertion is opt-in per host.
- [**Node in CI is new surface**] → Pinned versions, one lockfile, and the build step fails loudly.
  It is genuinely new risk and is accepted for the reason in decision 8.
- [**`apps/helm-desktop` is coverage-exempt as an "empty shell"**] → It stops being empty. The
  exemption must be re-stated with a reason (thin IPC glue, verified by the acceptance run rather
  than by unit coverage) or replaced with a floor. Silently inheriting it would be the
  greenwashing `ci.yml`'s own header warns against.

## Migration Plan

Additive; nothing consumes the desktop shell today and no existing behaviour changes. `helm-cli`
remains the headless product loop and its e2e gate is untouched. Rollback is `git revert` plus
dropping the Node step from CI — there is no persisted state and no external contract.

## Open Questions

- **Does chord resolution belong on the hot path per keystroke, or should the frontend cache the
  resolved keymap?** Decision 2 says resolve in core every time, and R2 will show whether that is
  affordable. If it is not, the fix is a core-side query returning the whole binding table once
  (already exists as `commands list`), not a frontend keymap.
- **What is the honest coverage policy for a Tauri shell?** Deferred to the CI task group, where the
  answer has to be written down either way.
- **Where does the acceptance run live** — a `cargo test` that spawns the binary, or a script in CI
  like the benchmark gate? The benchmark-gate precedent suggests the latter; the task group settles
  it against how `forge e2e` will drive it.
