## Context

Spawning `gio mount` with captured stdio cannot show Cinnamon’s login window.
The `gio` CLI writes a TTY prompt to stdout. Nemo works because it uses GTK
`MountOperation` with GVfs. Helm is not an SMB client (ADR-0038).

## Goals / Non-Goals

**Goals:**

- Linux desktop Open/connect shows the OS GVfs/GTK credential dialog.
- Helm never sees or stores the SMB password.
- CLI `--open` can prompt in the terminal that launched it.
- Auto-reconnect never pops a dialog at workspace open.
- Skip-if-listed and Location-wins stay as in ADR-0092.

**Non-Goals:**

- Helm SMB password fields, in-app SMB, NFS/WebDAV, changing macOS/Windows
  argv, redesigning the add-location form.

## Decisions

1. **Desktop Linux uses GIO + GTK MountOperation.** `helm-desktop` injects a
   `SystemOpener` whose `invoke_wait` calls `gio::File::mount_enclosing_volume`
   with `gtk::MountOperation` on the GTK main context, bounded by the existing
   five-minute wait. Parent window is the Tauri GTK window when available,
   otherwise `None` (dialog still appears).
2. **No GTK in helm-core / helm-cli.** Core still calls `invoke_wait`. CLI
   keeps `OsSystemOpener` but inherits stdin/stdout/stderr for `invoke_wait`
   so a TTY prompt works.
3. **Auto-reconnect stays the spawn/GIO-null path with the 2s bound** and no
   `MountOperation` UI. If GVfs has a saved login, remount may succeed; if
   not, the secret-free report records failure and the workspace still opens.
4. **Preview/Copy may still show `gio mount`.** That line is the operator
   command. Desktop Open does not spawn it.
5. **Amend ADR-0092.** Do not reopen ADR-0038.

## Risks / Trade-offs

- [GTK main-thread] → schedule the mount on the default GMainContext; wait on
  a channel with the existing budget.
- [User cancels the dialog] → GIO error; no Location → typed failure; pane
  unchanged.
- [Headless CI cannot click the dialog] → do not claim a live NAS e2e; prove
  wiring (desktop uses the GTK opener; CLI inherits stdio; FakeOpener still
  covers core).
- [GTK 3 vs 4] → use gtk 0.18 (GTK 3), already linked by WebKitGTK.

## Migration Plan

Rebuild `helm-desktop` including the frontend dist. No store migration.

## Open Questions

None.
