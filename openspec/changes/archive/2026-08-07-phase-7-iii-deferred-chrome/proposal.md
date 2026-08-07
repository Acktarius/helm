# Proposal: phase-7-iii-deferred-chrome

## Why

Four MVP checklist items (find, view, quick-view, multi-rename) plus the connection
workflow are blocked on nothing but desktop chrome: the core capabilities shipped in
Phases 5/6 and are CLI-proven, but no desktop surface renders them — F3, Ctrl+Q, Alt+F7
and Ctrl+M dispatch real core work invisibly. Amendment A1 (2026-08-06, V2-PLAN §2)
pulled this chrome back into MVP as Phase 7 slice 7-iii after the 2026-08-05 checklist
reconciliation exposed the MVP↔V2 circularity.

Exploration corrected the slice's premise: this is *not* pure frontend projection. The
wire API has no read surface for any of the four features — `Command::Execute` returns
`Ok(None)`, and `helm-cli` reaches viewer/find/rename/connections state through
in-process `Workspace` methods the bridge-gated desktop structurally cannot call. The
slice therefore lands a wire-API foundation first, then the chrome.

## What Changes

- **Wire-API foundation (helm-api + helm-core dispatch):** new typed queries —
  `View`/`QuickView` (mode-tagged text/hex/image windows + session meta), `Find`
  (existing `WindowResult` + progress meta), `MultiRenamePreview` (rows + undo status),
  `Connections` (saved connections + connected/credential status). Typed
  `HostKeyUntrusted`/`HostKeyMismatch` error kinds replace generic `Vfs` for host-key
  failures. `CredentialStore` gains an existence check (`has`) that never returns the
  secret. Schema snapshot and generated frontend types updated (ADR-0018). No new Event
  variants: surfaces re-query after commands; the find panel polls while open.
- **CLI parity (P2):** scripted-workspace directives `query find`/`query view`/`query
  quick-view` and `connections list` move onto the new wire queries (same output
  contracts), eliminating the CLI/wire drift.
- **F3 viewer window:** full-app modal over `ViewerSession` — virtualized bounded
  text/hex windows (ADR-0042 discipline: a 2 GB file never loads into memory), image
  info/preview, mode switch, goto, close.
- **Ctrl+Q quick-view:** inactive-pane overlay rendering the first window of the
  cursor-synced quick-view session; workspace chords stay live.
- **Alt+F7 find panel:** query form + virtualized results over `Find` windows with
  honest progress states; Enter jumps, feed-to-listbox selects, Esc cancels.
- **Ctrl+M multi-rename dialog:** rule inputs with live before→after preview rows
  (status-colored), Apply gated on collision-free preview (core stays authoritative),
  single-slot Undo wired to job completion state.
- **Connection manager:** palette-reachable overlay (`connections.manager_open`, no
  default chord per V2 D12) listing saved connections with connected + credential
  badges; save/edit/delete; connect with structural TOFU prompt (accept-new re-dispatch;
  mismatch always refused); first-time password entry via `locations.connect` with
  keychain store.
- **Relative perf gate (V2 D10, minimal):** committed VM baseline of autorun perf
  reports + CI comparator with tolerance; new viewer-scroll autorun segment. Absolute
  frame budgets stay `HELM_UI_TRUST_TIMING`-gated (R9 unchanged).
- **Acceptance:** one autorun mode per new surface (success derived from fresh core
  re-queries) and Playwright specs per surface on the existing harness.

No breaking changes: all API additions are new enum variants/fields behind the
schema-snapshot guard; existing commands, bindings, and bridge entry points are
untouched.

## Capabilities

### New Capabilities

- `desktop-viewer`: F3 viewer window and Ctrl+Q quick-view chrome in the desktop shell —
  bounded windowed rendering, mode handling, open/close/goto behavior.
- `desktop-find`: Alt+F7 find panel — start form, virtualized streaming results,
  progress states, jump / feed-to-listbox / cancel.
- `desktop-multi-rename`: Ctrl+M dialog — live preview rows, apply gating on preview
  status, single-slot undo surfaced honestly.
- `desktop-connections`: connection manager overlay — saved-connection CRUD, connect
  flows, keychain badge, TOFU prompt semantics.

### Modified Capabilities

- `frontend-api`: read queries for viewer/quick-view/find/multi-rename-preview/
  connections state; typed host-key error kinds; unchanged Execute semantics.
- `credentials-keychain`: credential existence check without secret retrieval.
- `shell-acceptance`: autorun modes for the four new surfaces; recorded VM perf baseline
  with relative regression comparison in CI.

## Impact

- **Crates:** `helm-api` (Query/QueryResult/ApiErrorKind + snapshot), `helm-core`
  (dispatch handle_query arms; no new workspace capabilities), `helm-platform`
  (CredentialStore trait + fake store), `helm-vfs` (host-key error mapping only).
- **Apps:** `apps/helm-desktop` — frontend overlays/components, routing/suppression
  registration, autorun modes (`acceptance.rs` + `main.tsx` + `*-autorun.ts`),
  Playwright specs; `bridge.rs` untouched (purity tests must stay green unmodified).
  `apps/helm-cli` — directive/read-path migration to wire queries.
- **CI:** perf-baseline comparator joins the existing autorun jobs.
- **Docs:** MVP-PLAN §5 checklist items updated only where a desktop user can actually
  perform the capability; ADRs per archived-change policy for the API additions and the
  perf gate.
- **Out of scope:** helm-tui surfaces (V2-c), fn-bar/mouse discoverability (V2-b), new
  Event variants, SMB in-app connect (ADR-0038), NAS auto-registration (ADR-0039), R9
  closure, viewer editing, regex rename scripting.

## Decision record

- [ADR-0061](../../../../docs/adr/0061-chrome-domain-state-via-query.md) — domain state for viewer / find / multi-rename / connections is read via Query (not Execute payloads or shell Tauri commands); typed host-key errors; `CredentialStore::has`.
- [ADR-0062](../../../../docs/adr/0062-relative-desktop-perf-baseline.md) — relative desktop perf gate from a committed VM baseline (`max(+25%, +2 ms)` + one re-run).
