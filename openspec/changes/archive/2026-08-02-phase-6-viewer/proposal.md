## Why

Phase 6 requires an F3 internal viewer so operators can inspect text, hex, and
images without an external editor — including multi-GB logs that must never be
loaded whole into memory. Find (6a) already proved chunked `ReadHandle` I/O;
the viewer is the next TC daily-driver gap and the MVP exit criterion for view.

## What Changes

- Add a **VFS-generic ViewerSession** in core: open via `VfsProvider::read`,
  stream with bounded `ReadHandle::read` chunks, sparse index + re-open/skip
  for windowed access (no VFS seek in this slice).
- Support **text** (UTF-8 / lossy fallback + encoding report), **hex** dump
  windows, and **image** sniff (magic + dimensions; optional small-file
  preview bytes).
- Best-effort **syntax spans** on the current text window for common
  extensions (keyword/regex; no theme engine required).
- Register `view.open` / `view.close` / `view.set_mode` (and `view.goto` if
  needed), bind **F3** → `view.open`, ship `helm-cli view` + e2e.
- Docs, MVP-PLAN 6b notes, ADR for streaming viewer session.

**Not in this change:** Ctrl+Q quick view, VFS seek API, full image polish /
decode pipeline, syntect themes, F4 external editor, desktop/TUI viewer chrome.

## Capabilities

### New Capabilities

- `internal-viewer`: Streaming windowed viewer over any `VfsProvider` (text /
  hex / image meta), encoding detection, optional light syntax spans, CLI
  product loop.

### Modified Capabilities

- `command-registry`: Register `view.open` / `view.close` / `view.set_mode`
  (and `view.goto` if present) with schemars args and palette titles.
- `keymap`: Default binding F3 → `view.open`.

## Impact

- **Crates:** `helm-core` (viewer module, workspace wiring, catalog),
  `helm-api` (query/args/result shapes as needed), `helm-cli` (`view`
  subcommand + tests), docs/ADR/MVP-PLAN; FakeVfs via existing testkit.
- **Downstream:** later frontends consume the same window/meta query; P2 done
  via `helm-cli`.
- **Deps:** prefer hand-rolled encoding/hex/image-header/syntax helpers; any
  new crate requires tech-stack + ADR note.

## Decision record

This change is recorded as ADR-0042
(`docs/adr/0042-streaming-internal-viewer.md`) — streaming ViewerSession over
sequential ReadHandle; sparse index + re-open/skip (no VFS seek); text/hex/
image-meta; F3 + helm-cli view product loop.
