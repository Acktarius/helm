## Why

Helm's Properties dialog reports a short list of fields core could answer — type,
size, times, permissions, link target. The system's own dialog is what users
already know, already trust for a given file type, and already extends: it shows
the resolved application association, per-type detail (media duration, image
dimensions, document author), sharing and security tabs, and whatever the desktop
adds. Total Commander on Windows does not reimplement any of that; it calls
`SHObjectProperties` and shows the shell dialog.

Linux has the same facility and it is a freedesktop standard, not a per-desktop
hack: `org.freedesktop.FileManager1.ShowItemProperties`, implemented by Nautilus,
Dolphin, Nemo, Caja, Thunar and PCManFM. It is present on this development
machine today (Cinnamon/Nemo). Notably, Double Commander does *not* use it — on
Linux it falls back to its own hand-rolled dialog, which is roughly where Helm is
now. Adopting the standard is a chance to be better than the closest comparable
file manager rather than merely match it.

Helm's own dialog still has to exist: archive members and remote providers have
no OS-accessible path, and `helm-cli` has no desktop at all. It becomes the
fallback rather than the default.

## What Changes

- `file.properties` opens the **operating system's** Properties dialog when every
  file in the chosen set has an OS-accessible path.
- When any chosen file has no OS path, or the platform facility is unavailable or
  fails, Helm falls back to its existing bounded Properties dialog and says why —
  the user always gets an answer, never a dead command.
- A new platform capability exposes "show system properties for these paths"
  behind an injectable service, alongside the existing clipboard, drag and
  application-launch adapters:
  - **Linux** — `org.freedesktop.FileManager1.ShowItemProperties(URIs, StartupId)`
    over the session bus, using the GIO D-Bus client already in the dependency
    tree. No new dependency.
  - **Windows** — `SHObjectProperties`, through the `windows` crate already
    present for the CF_HDROP drag work. No new dependency.
  - **macOS** — Finder "Get Info" via the existing AppKit/objc2 stack.
- The handoff is bounded: a count limit on how many items may be handed over in
  one request, exact path preservation, and a refusal — not a silent truncation —
  when the set exceeds it.
- The request is fire-and-forget from Helm's side and never blocks navigation:
  Helm asks the desktop to show a dialog and does not own that window's lifetime.
- `helm-cli` gains a way to exercise the handoff decision headlessly (which route
  a given chosen set would take, and why) without requiring a desktop session.

## Capabilities

### New Capabilities

- `system-file-properties`: Handing an OS-accessible chosen set to the desktop's
  own Properties dialog, with a bounded request, exact paths, an explicit
  per-platform support answer, and a truthful fallback when the OS route is not
  available.

### Modified Capabilities

- `file-information`: `file.properties` gains its route decision — system dialog
  when every chosen file has an OS path, Helm's bounded dialog otherwise. The
  existing on-demand metadata requirements are unchanged and remain the fallback
  path's contract.
- `command-registry`: `file.properties`' documented behaviour changes from "opens
  Helm's Properties dialog" to "opens the system dialog, falling back to Helm's",
  and the failure of the OS route must be visible rather than presented as
  success.

## Impact

`helm-platform` (new file-properties service plus its Linux/Windows/macOS
adapters and a fake for tests), `helm-api` (an additive command/result for the
handoff — a deliberate schema snapshot change), `helm-core` (route decision on
the existing chosen-set export), `helm-cli` (headless proof path), the desktop
shell (dispatch the handoff, surface refusals, keep the existing dialog as
fallback), TUI compilation against the shared contracts, and the user/developer
docs. No new third-party dependency on any platform. No change to what Helm's own
dialog reports, and no new filesystem work on the listing path.

Platform reality to carry honestly: only Linux/X11 can be runtime-verified on the
current development host, exactly as with the clipboard and drag adapters shipped
in `desktop-file-tools`. Windows and macOS routes will compile and be unit-tested
without runtime proof, and the change must say so rather than implying parity.
