## Context

`VfsProvider::read` yields a sequential `ReadHandle` only (no seek / `read_at`).
Find-files already uses chunked reads and FakeVfs declared-size zeros for
large-file proofs. Listing/find sessions expose bounded `query_window`
semantics (ADR-0002). F3 is documented in ARCHITECTURE but unbound; `view.sort`
is listing column sort and must not be overloaded. No encoding/image/syntax
crates are in the workspace stack yet.

## Goals / Non-Goals

**Goals:**

- Core-owned ViewerSession: text / hex / image-meta modes over any provider
  with `capabilities().read`.
- Never load an entire file on the product path (`read_to_end` forbidden for
  viewer I/O); prove with multi-GB FakeVfs zeros + bounded buffers.
- Encoding: BOM-aware UTF-8 or lossy UTF-8 with reported encoding.
- Hex windows; image magic + dimensions (+ optional small preview).
- Light window-local syntax spans for a short extension list.
- Commands + F3; `helm-cli view`; FakeVfs tests; e2e; docs + ADR.

**Non-Goals:**

- VFS seek / mmap / provider-specific fast paths.
- Ctrl+Q quick-view pane chrome.
- Full image decode/resize polish; syntect themes.
- Desktop/TUI viewer UI (headless P2 first).
- F4 external editor.

## Decisions

### 1. ViewerSession with re-open/skip (no VFS seek)

**Chosen:** Sparse byte-offset index (line starts for text; fixed stride for
hex). Window queries re-open the path and skip to the indexed byte offset when
needed. Scanning past the indexed prefix continues forward.

**Rejected:** Extending `ReadSource` with seek this slice (cross-provider
contract); local mmap (not VFS-generic).

### 2. Dedicated session (parallel to FindSession)

**Chosen:** Workspace holds an optional active ViewerSession with a dedicated
bounded query (`query view` / API equivalent), not ListingSession.

**Rejected:** Stuffing file bytes into listing rows.

### 3. Mode detection

**Chosen:** `view.open` accepts optional mode override; default **auto**:
image magic → Image; high NUL density or explicit hex → Hex; else Text.
`view.set_mode` switches modes on the open session.

### 4. Encoding

**Chosen:** Strip UTF-8 BOM when present; if body is valid UTF-8 → `Utf8`;
else decode with lossy UTF-8 → `Utf8Lossy`. No full charset detector crate
unless forced later.

### 5. Image path is metadata-first

**Chosen:** Parse PNG/JPEG/GIF/WebP (and BMP if cheap) dimensions from headers.
If `metadata.size` ≤ small threshold (e.g. 512 KiB), may include raw preview
bytes in the query result; otherwise meta only.

### 6. Syntax = window-local regex/keywords

**Chosen:** Map extension → language; annotate current text window with span
list (start/end/kind). No theme. Prefer zero new deps.

### 7. CLI

**Chosen:** `helm-cli view PATH [--mode text|hex|image|auto] [--offset N]
[--len N]` plus workspace `exec view.*` / `query view` for sessioned tests.
E2e asserts domain window content / image meta / large-file bound, not
pretty-print alone.

### 8. Commands

| Id | Role |
| -- | ---- |
| `view.open` | Open path under cursor or args path |
| `view.close` | Drop session |
| `view.set_mode` | Text / Hex / Image |
| `view.goto` | Optional: set window offset for e2e / scripts |

F3 → `view.open`.

## Risks / Trade-offs

- [Re-open+skip to end of multi-GB is slow] → Accept for MVP correctness;
  document; future VFS seek can accelerate. Tests assert memory, not latency.
- [Lossy UTF-8 mislabels legacy encodings] → Report encoding; DEFER chardet.
- [Binary in text mode is ugly] → Auto hex heuristic + explicit hex mode.
- [Syntax false positives] → Best-effort; spans advisory only.

## Migration Plan

Greenfield. Archive → ADR for streaming viewer + no full-file load.

## Open Questions

None — operator waived approvals; design locked.
