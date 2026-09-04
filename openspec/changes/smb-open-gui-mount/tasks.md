## 1. Desktop Linux Open uses GTK MountOperation

- [x] 1.1 Linux `helm-desktop` injects a `SystemOpener` whose `invoke_wait` mounts via GIO `mount_enclosing_volume` and GTK `MountOperation` on the GTK main context (five-minute bound). Core Open sequence unchanged (skip-if-listed, Location-wins). Helm never reads the password. Errors are GIO/GVfs text, not an `xdg-open` hint. Desktop tests assert this opener is used and that a stdio-captured `gio` child is not.

## 3. Already-mounted GVfs share opens without an error

- [x] 3.1 Linux drive probe lists GVfs `smb-share:` children as network Locations (not the FUSE parent). `gio`/`GIO` “already mounted” is opener success. Open and auto-reconnect navigate or register success instead of showing that error.
