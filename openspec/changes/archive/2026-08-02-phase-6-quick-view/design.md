## Context

ADR-0042 / slice 6b shipped `ViewerSession` and F3 (`view.open` / `close` /
`set_mode` / `goto`) with workspace holding one F3 viewer session. MVP-PLAN
deferred Ctrl+Q: inactive pane becomes a live preview of the active cursor
file. Listings already exist on both panes; frontends are not shipping chrome
yet — P2 is headless via `helm-cli`.

## Goals / Non-Goals

**Goals:**

- Toggleable quick-view overlay (`view.quick_toggle`, `Ctrl+Q`).
- Dedicated QV `ViewerSession` synced to active-pane cursor path while on.
- Inactive pane listings preserved underneath (restore = clear overlay).
- F3 viewer session independent of QV.
- helm-cli / e2e proof of toggle, live sync, and restore.

**Non-Goals:**

- Desktop/TUI rendering of the inactive pane as preview chrome.
- Destroying or swapping inactive `ListingSession` on toggle.
- Merging QV into the F3 `viewer_session` field.
- VFS seek, F4 editor, independent QV scroll UX beyond default window offset.

## Decisions

### 1. Separate QV session + boolean overlay (not F3 reuse)

**Chosen:** `quick_view_enabled: bool` + `quick_view_session: Option<ViewerSession>`
on `Workspace`, beside the existing F3 `viewer_session`.

**Rejected:** Reusing F3 session (toggle/close collisions); pane presentation
enum rewrite (unnecessary for headless P2).

### 2. Overlay, not listing replacement

**Chosen:** Both pane listing sessions stay open. QV is presentation state +
preview session. Disable clears QV session only.

**Rejected:** Navigating inactive pane into a synthetic preview path (wrong
model; breaks restore).

### 3. Sync on cursor mutation

**Chosen:** Central `sync_quick_view()` from toggle-on and cursor-changing
paths. Directory / unreadable → clear QV session content but keep
`quick_view_enabled` true.

**Rejected:** Lazy sync only on query (stale path risk; harder e2e story).

### 4. Commands / keymap

**Chosen:** Single `view.quick_toggle`; `Ctrl+Q` in default keymap. Query
surface `query quick-view` (CLI) mirroring `query view` shapes.

**Rejected:** Separate on/off commands (unnecessary for TC parity).

### 5. ADR

**Chosen:** Prefer thin ADR-0043 at archive if dual-session / overlay is judged
architectural; else stamp No ADR on proposal. Decide via archive-to-adr.

## Risks / Trade-offs

- [Two ViewerSessions open] → Accept; document F3 vs QV independence; both
  still bounded-buffer.
- [Missed cursor mutation path skips sync] → Central helper + tests for
  cursor.up/down at minimum; extend if other setters found.
- [Directory under cursor] → Soft empty preview; toggle stays on (TC-like).

## Migration Plan

Greenfield on `phase-6-viewer` tip. No data migration. Archive → ADR judgment.

## Open Questions

None — operator waived approvals; design locked to Approach B.
