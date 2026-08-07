# Design: phase-7-iii-deferred-chrome

## Context

Core and CLI for viewer (ADR-0042), quick-view (ADR-0043), find (ADR-0041), multi-rename
(ADR-0045) and connections (ADR-0040/0037) shipped in Phases 5/6. The desktop routes
F3/Ctrl+Q/Alt+F7/Ctrl+M keypresses to `Command::Execute` already — core does the work,
nothing renders. Exploration (session brainstorm notes) established the structural
reason: `Command::Execute` always returns `Ok(None)` and `helm-api` has no read queries
for any of these features; `helm-cli` reads `Workspace` in-process, a door the
bridge-purity tests deliberately close to the desktop. Payload types are already
serde-shaped core-side (`TextWindow`, `HexWindow`, `ImageInfo`, `PreviewRow`,
`SavedConnection`; `FindSession::query_window` already returns `helm_api::WindowResult`).

Constraints: founding principles P1–P4 (budgets, headless parity, TC keymap, harness
contract); bridge purity (no product logic above `bridge.rs`, no new bridge entry
points); schema snapshot guard (ADR-0018); no-motion-on-rows (`check:row-motion`);
overlay conventions established by 2B-ii and 7-ii (native `<dialog>`, `.tsx`/`.ts`
split, tokens only, listbox focus model, suppression registry); dev environment is a VM
with a software rasteriser (V2 D10: relative perf gating, absolute budgets stay
`HELM_UI_TRUST_TIMING`-gated).

## Goals / Non-Goals

**Goals:**

- A desktop user can view (F3), quick-view (Ctrl+Q), find (Alt+F7), multi-rename
  (Ctrl+M), and manage/connect saved connections — the four MVP checklist items plus the
  connection workflow, each proven by an autorun mode and Playwright coverage.
- A wire read API for those five feature states, schema-guarded and consumed identically
  by desktop and (for the scripted directives) helm-cli.
- Typed TOFU errors and a keychain existence check so the connect dialog is structural,
  not string-matched.
- A minimal relative perf gate: recorded VM baseline + CI comparator + viewer-scroll
  measurement.

**Non-Goals:**

- helm-tui surfaces (V2-c); fn-bar/mouse/discoverability chrome (V2-b); identity pass
  (V2-d). New Event variants. Global find index. Viewer editing. Regex rename scripting.
  SMB in-app connect (ADR-0038) and NAS auto-registration (ADR-0039) stand. R9 closure
  and absolute frame-budget enforcement. Rewiring `helm-cli multi-rename`'s in-process
  convenience path.

## Decisions

1. **Typed Query/QueryResult variants, not Execute payloads, not shell commands.**
   `Query::View`/`QuickView` → mode-tagged window + session meta; `Query::Find {offset,
   len}` → `WindowResult` + progress meta; `Query::MultiRenamePreview` → rows + undo
   status; `Query::Connections` → saved connections + connected/credential status.
   *Alternatives:* widening `Command::Execute` return (changes every command's contract
   for a read problem); shell-owned Tauri commands like `queue_status` (that precedent is
   shell-local policy; these are core domain state — bypass breaks P2 and bridge
   purity). Precedent followed: `Query::Hotlist`, ADR-0056 locations query.
2. **Polling over events.** Find panel re-queries every ~250 ms while open until
   `is_complete`; other surfaces re-query after the commands that mutate them.
   *Alternative:* `Event::FindUpdated`/`ViewerChanged` — rejected this slice to keep the
   event schema stable; every poll is a bounded windowed query. Revisit with
   instrumentation evidence.
3. **Typed host-key errors.** `ApiErrorKind::HostKeyUntrusted { host, port }` (TOFU
   decision point → prompt, accept re-dispatches with `accept_new_host_key`) and
   `HostKeyMismatch` (always a refusal surface, never auto-accept). *Alternative:*
   string-matching generic `Vfs` reasons — a security prompt must not hang off prose.
4. **`CredentialStore::has()`** for the "password on file" badge; never fetches the
   secret. Fake store implements it for tests.
5. **CLI parity through the same wire queries.** Scripted-workspace `query
   find/view/quick-view` directives and `helm-cli connections list` switch from
   in-process `Workspace` reads to `handle_query`, preserving output contracts. This
   makes P2 parity real for the read path and keeps one contract under test.
6. **Surface shapes.** Viewer: full-app modal `<dialog>`, virtualized text/hex windows
   (same discipline as the panel — bounded requests, never whole-file), image preview
   from `ImageInfo` (data URI) with an honest too-large state. Quick-view: replaces the
   *inactive* pane's content, first window + meta only, workspace chords stay live (no
   suppression entry). Find: dialog with start form + virtualized results; progress
   footer driven by `EnumerationPhase`; Enter=jump, feed-to-listbox, Esc=cancel.
   Multi-rename: dialog; every rule edit dispatches preview then re-queries; Apply
   disabled while any Collision/Invalid (core refusal stays authoritative); Undo enabled
   from queried undo status. Connections: overlay opened by new ui-category command
   `connections.manager_open` (palette-reachable, no default chord — V2 D12); list with
   connected + credential badges; connect/save/delete; first-time password entry routes
   `locations.connect` with `store_password: true` (keeps `connections.*` schema
   secret-free).
7. **All overlays follow the 7-ii conventions**: native `<dialog class="shell-overlay">`
   + single close-event convergence; `.tsx` glue + pure `.ts` logic (vitest, node env);
   `overlays/routing.ts` + `main.tsx` signal + `overlays/suppress.ts` registration per
   surface (quick-view excepted from suppression by design); tokens only; row-actions
   strip; `aria-activedescendant` listboxes.
8. **Relative perf gate, minimal.** Committed `perf-baseline.json` recorded from the
   existing `HELM_UI_RESULT` report on this VM; a comparator script fails CI when p95
   regresses beyond tolerance; a viewer-scroll autorun segment measures the one new hot
   path. Absolute budgets and R9 semantics untouched. **Fixed at review (2026-08-07):**
   tolerance is `max(+25%, +2 ms absolute)` per metric — the absolute floor keeps the
   stable 1–2 ms roundtrip numbers from tripping on sub-millisecond noise; the baseline
   records the **median of 3 runs**; the comparator **re-runs once** before failing so a
   single flake never reds the gate (an always-red gate gets ignored — the R9 lesson).
9. **Autorun honesty.** Each new mode reports success only from a fresh core re-query
   (INTRO_UI_OK/CONFIG_UI_OK rule); new reporter commands register in
   `generate_handler!` (structurally enforced by the handler-registration test).

## Risks / Trade-offs

- [Viewer scroll over wire queries may be slower than the listing path] → same windowed
  discipline and instrumentation; viewer-scroll autorun segment measures it from day
  one; relative gate catches regressions. Roundtrip budget (5 ms) already proven for
  windowed IPC.
- [Polling find progress could hide mid-walk stalls or waste roundtrips] → poll only
  while the panel is open, stop at `is_complete`; `EnumerationPhase` renders honestly
  (Enumerating/Failed), no fake "done".
- [Quick-view without independent scrolling may disappoint TC muscle memory] → accepted
  for MVP (matches CLI parity floor); V2 polish item; documented in the checklist item
  wording.
- [TOFU prompt is a security surface] → mismatch is never acceptable-from-the-dialog;
  accept-new is an explicit re-dispatch carrying the fingerprint context; both paths get
  Playwright + autorun coverage and per-task review (high-risk floor applies to the
  connections group).
- [Schema snapshot churn] → one foundation group lands all variants at once; frontend
  types regenerate from the snapshot (ADR-0018), so drift is compile-visible.
- [Baseline recorded on a software rasteriser] → the gate is explicitly *relative to
  this VM*; the baseline file records host provenance (per shell-acceptance's
  "measurements state the hardware they came from").

## Migration Plan

Additive API variants only — no wire-format break, no data migration. Groups land in
order (foundation → viewer → quick-view → find → multi-rename → connections → perf
gate/docs); each UI group is independently revertable. Rollback = revert the group's
commits; the schema snapshot pins the API at each step.

## Open Questions

None — all three plan-review questions were decided by the operator on 2026-08-07:

1. **Perf tolerance:** `max(+25%, +2 ms)` on p95, median-of-3 baseline, one automatic
   re-run before failing (folded into Decision 8).
2. **Connections loop depth: full loop.** The autorun drives save → first-time connect
   with TOFU accept against a fresh known_hosts → verifies connected state *and one
   remote listing query through the connected location* → disconnect → delete, plus a
   host-key-mismatch refusal assertion. Rationale: the SFTP fixture already exists, so
   this is fixture-level work, and a shallower loop would pass against exactly the
   unwired connect path this slice exists to close.
3. **One tracked change, 7 groups.** The API foundation's named consumers are the chrome
   groups — splitting it out would ship queries without a production consumer (the
   consumer–producer rule's own smell). Per-group checkpoints give review boundaries;
   splitting mid-flight remains possible if implement drags.
