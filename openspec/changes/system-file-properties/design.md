## Context

`desktop-file-tools` shipped an on-demand Properties dialog: `PrepareFileTool`
starts bounded metadata work on a worker outside the workspace lock, and
`Query::FileTool` pages the result. That machinery is sound and stays — this
change puts the operating system's own dialog in front of it for the common case
where every chosen file is a real local file.

Helm already owns three comparable OS handoffs, and this one should look like
them rather than invent a fourth shape: the clipboard adapters, the drag
adapters, and Open With's application launch. All three sit behind injectable
`helm-platform` services, require OS-accessible paths, refuse with an action hint
rather than downloading anything, and are faked in tests.

Verified facts this design rests on (checked on the development host, not
assumed):

- `org.freedesktop.FileManager1` is present on the session bus under
  Cinnamon/Nemo. Introspection gives `ShowItemProperties(URIs: as, StartupId: s)`
  alongside `ShowItems` and `ShowFolders`.
- `gio` 0.18 — already a dependency for the clipboard and SMB work — provides
  `DBusProxy` and `DBusConnection`, so the Linux route needs no new crate.
- The `windows` crate 0.61 with `Win32_UI_Shell` is already a dependency from the
  CF_HDROP drag work, which is where `SHObjectProperties` lives.

## Goals / Non-Goals

**Goals:** the familiar system dialog for ordinary local files; one command and
one habit; an honest, visible fallback for everything else; no new dependency; no
new work on the listing path; a headless proof path for the route decision.

**Non-Goals:** reimplementing or extending Helm's own dialog; owning the system
dialog's window, position or lifetime; editing permissions or any other property;
embedding a native dialog inside the webview; making remote or archive files
appear to have OS paths.

## Decisions

1. **Route on the chosen set's OS-path completeness, decided in core.** The same
   bounded selection-or-cursor export the clipboard and drag handoffs use already
   answers "does every entry have an `os_path`". Reuse it. Core returns the route
   plus the exact paths; the shell performs the handoff. Deciding in core is what
   makes the decision testable headlessly and keeps one definition of "the chosen
   set" across every file tool. *Alternative rejected:* let the desktop inspect
   paths itself — it would duplicate the rule and drift from the export contract.

2. **All-or-nothing, not a partial handoff.** If any chosen file lacks an OS
   path, the whole request falls back to Helm's dialog. Showing the system dialog
   for some files and Helm's for others would be a confusing answer to a single
   command, and silently dropping the rest would be worse. The fallback message
   names why.

3. **Fire-and-forget with an acknowledged result, not a tracked window.** Helm
   asks the desktop to show properties and learns only whether the request was
   accepted. It does not poll, does not own the window, and does not block
   navigation. On Linux the D-Bus call is made off the UI thread with a bounded
   timeout, because an unresponsive file manager must not wedge Helm.
   *Alternative rejected:* trying to track the dialog's lifetime — no platform
   offers that uniformly, and every approximation would be a lie.

4. **Failure falls back rather than erroring out.** A D-Bus name that does not
   activate, a refusing shell call, or a timeout returns Helm to its own dialog
   with a message saying the system dialog was unavailable. The user's intent was
   "tell me about this file", and Helm can still do that. A bare error would be a
   regression against today's behaviour.

5. **Bounded like every other handoff.** A count cap on items per request,
   checked before collection, with an actionable refusal rather than truncation —
   matching the existing 16,384-entry / 8 MiB handoff limits in spirit and
   reusing their machinery. Paths cross as exact structured values; on Linux they
   are converted to URIs with GIO's file-URI API, never by string-concatenating
   `file://` onto a displayed name.

6. **Per-platform support is reported, not assumed.** The service answers whether
   the route exists on this system, so the desktop can decide before promising
   anything and the CLI can report it. On Linux "available" means the bus name is
   activatable; that is a real check, not a compile-time guess.

7. **macOS gets Finder "Get Info", and its limits are stated.** Driving Finder
   means an Apple Events round trip and the automation permission that implies.
   If that permission is absent the route reports unavailable and Helm falls
   back — the same shape as every other failure, and no worse than today.

## Risks / Trade-offs

- **The system dialog is another application's window.** → Helm cannot guarantee
  it appears focused, on the right monitor, or at all on an unusual desktop. The
  fallback and the honest "unavailable" answer are the mitigation; docs must not
  promise placement.
- **A wedged file manager could hang the D-Bus call.** → Bounded timeout, call
  made off the UI thread, failure routes to the fallback. This is the same hazard
  the SMB work already handles for `gio` calls.
- **Behaviour changes for an existing command.** → `file.properties` currently
  always opens Helm's dialog; after this it usually will not. Users who preferred
  the old dialog lose it as the default. Mitigation: the fallback is unchanged and
  still reachable, and the change is documented in the user guide and TC
  migration sheet rather than shipped silently.
- **Only Linux can be runtime-verified here.** → Same limitation as the clipboard
  and drag adapters. Windows and macOS routes get unit tests and compilation
  proof; the docs and verification record must say plainly that no runtime
  verification exists, and must not imply parity.
- **Multi-select behaviour differs between desktops.** Some file managers open
  one dialog per item, some a combined one. → Helm does not normalise this; it
  hands over the set and says so. The item cap keeps a mis-click from opening
  hundreds of windows.

## Migration Plan

Additive API command and result; the schema snapshot changes deliberately and
typed clients regenerate. No stored settings change, no session-format change.
Rolling back is removing the route decision so `file.properties` always takes the
fallback — which is exactly today's behaviour, so rollback is safe and total.

## Open Questions

- Should the item cap be a fixed constant or a setting? Starting fixed; a setting
  can follow if anyone hits it legitimately.
- Should `file.properties` keep an explicit "use Helm's dialog" escape hatch for
  users who prefer it? Not in this change; revisit if asked for.
