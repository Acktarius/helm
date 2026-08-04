# Proposal: phase-2b-ii-session-restore

## Why

Phase 2B-ii MVP exit still requires session state (panes, tabs, cursor) to
live in core and restore on restart. Today every desktop/`helm-cli workspace`
open starts both panes on a fresh local root — tabs, selection, and directory
history die with the process. Overlays are done; Playwright is the next slice
after this one.

## What Changes

- Core: versioned `session.toml` store under `data_dir()` (injectable path),
  atomic saves, capture of panes/tabs/active side, cursor, selection, and
  per-tab directory history.
- Core: restore on workspace open — unreachable tab paths fall back to the
  safe local root; corrupt/missing store stays bootable (defaults + surfaced
  error).
- Core: debounced dirty saves on meaningful workspace changes + immediate
  flush on close; cursor/selection rebound by basename after listing settles.
- API: `Query::Session` and `Command::SessionFlush` (unbound); snapshot-guard
  + regenerate frontend types.
- CLI: `helm-cli workspace --session-store PATH`; product-loop e2e reopen
  prove.
- Desktop: attach default session store at open; flush on shutdown.
- **Not in this change:** Playwright, sort/filter restore, locations menu,
  remote auto-reconnect-on-restore, multi-instance sync.

## Capabilities

### New Capabilities

- `session-store`: versioned TOML session snapshot at `data_dir()/session.toml`
  — schema, load/save/defaults, injectable path, CLI/desktop wiring contract.

### Modified Capabilities

- `workspace-session`: open restores from session store (or defaults); capture
  + debounce + flush; unreachable path → safe root; name-based cursor/selection
  rebind.
- `frontend-api`: `Query::Session` and `Command::SessionFlush`; types
  snapshot-guarded.
- `desktop-shell`: load session store at open; flush on shutdown.
- `shell-acceptance`: product-loop evidence for restore round-trip (headless
  CLI; desktop flush wired).

## Impact

- `crates/helm-core` — new `session` module; workspace open/capture/flush hooks
- `crates/helm-api` (+ generated TS) — Session query/command + result types
- `apps/helm-cli` — `--session-store`; workspace open/close flush path
- `apps/helm-desktop` — store attach + shutdown flush
- Tests: unit round-trips + `helm-cli` e2e script under the change
- Docs: `docs/running-helm.md` session restore notes

## Decision record

This change is recorded as ADR-0053 (docs/adr/0053-session-store-separate-toml-in-core.md)
and ADR-0054 (docs/adr/0054-session-cursor-selection-by-basename.md).
