## Context

ADR-0092 split interactive Open (`xdg-open` / URL handler, 2s wait) from startup remount (`gio mount`). On Cinnamon/Nemo, `xdg-open smb://…` fails with GVfs “not mounted” and never shows “Authentication Required.” `gio mount <url>` does. Helm is not an SMB client (ADR-0038); credentials stay with the OS.

## Goals / Non-Goals

**Goals:**

- Interactive Open/connect run the planner argv so the OS auth dialog can appear.
- Wait long enough for the user to authenticate; then open a matching network Location in the pane.
- Already-mounted shares open without a spawn; `gio mount` non-zero after an existing Location still succeeds.
- Startup remount stays quiet (2s) and does not hang workspace open on a password dialog.

**Non-Goals:**

- In-app SMB, Helm-stored SMB passwords, NFS/WebDAV kinds, redesign of the add-location dialog, changing local `file.open_system`.

## Decisions

1. **One Open sequence, two wait bounds.** `locations.open_smb_assist` and saved connect share: rebuild plan → skip if listed → `invoke_wait(&plan.invoke, budget)` → refresh → matching Location wins even if the child failed → open pane when asked. Interactive budget is 5 minutes. Auto-reconnect uses 2 seconds and never opens a pane.
2. **Mount argv, not URL handler.** Linux `gio mount <url>` is what GVfs uses for the credential dialog. macOS/Windows keep the existing planner argv (`open` / `explorer` UNC).
3. **No poll API.** `gio mount` blocks until mount, cancel, or error. Waiting on the child is enough. Detach at the budget so Helm cannot hang forever.
4. **Amend ADR-0092**, do not reopen ADR-0038.

## Risks / Trade-offs

- [Desktop Open blocks while the OS dialog is up] → Accept; Tauri invoke has no short timeout in this app. Overlay stays until core returns.
- [User cancels the dialog] → Child fails; no Location → typed opener/miss error; pane unchanged.
- [Startup `gio mount` pops a GUI prompt] → 2s detach; failure goes to the existing secret-free auto-reconnect report; workspace still opens.
- [5-minute wait in tests] → FakeOpener ignores budget; PATH-hijack recorders exit immediately.

## Migration Plan

No store or API migration. Rebuild desktop/CLI. Existing `kind=smb` rows keep working.

## Open Questions

None. Interactive wait of 5 minutes is locked.
