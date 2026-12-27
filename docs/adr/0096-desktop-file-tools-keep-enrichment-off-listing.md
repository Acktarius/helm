# 0096. Desktop file tools keep enrichment off listing

- **Status**: Accepted
- **Date**: 2026-09-05
- **Area**: Core, platform, desktop
- **Related**: `openspec/changes/desktop-file-tools/`

## Context

Desktop file interchange, Properties, Open With, file-type icons and an extension column complete common file-manager workflows. Large-directory navigation speed is a release requirement. Native clipboard protocols and toolkit thread ownership differ across Linux, Windows and macOS.

## Decision

Keep file selection, stale-identity validation, explicit-source imports and operation outcomes in core, accessible to CLI clients. Native clipboard and drag adapters only exchange validated OS paths; imports reuse the operation queue. Clipboard cut declares intent, never immediate deletion, and native drag completion never authorizes Helm to delete an exported source. Use GTK's ordinary application clipboard protocol on Linux, Win32 file clipboard formats on Windows and AppKit file URLs on macOS, with narrow target-specific dependencies where needed. Toolkit-owned main-thread glue may live in the desktop shell, as existing GTK mount dialogs do; portable policy and codecs remain in `helm-platform`.

Resolve file-type artwork from bundled assets and already loaded names, deferred and bounded, with immediate generic fallback. Derive extension cells from existing visible names and reuse core sorting. Run explicit metadata/application probes separately from listing and outside the workspace lock, with bounded in-flight work. No optional feature introduces listing-time filesystem probes or full-directory frontend state.

File handoffs validate an opaque listing/find session identity alongside the existing generation. Allocate that identity once per session and carry one scalar per bounded window; generation alone can restart and cannot distinguish navigation away and back from the original rendered source.

Application suggestions admit URI-capable installed applications, not only file-capable ones: ordinary Linux desktop entries report `supports_files=false` with `supports_uris=true`, yet GIO delivers the exact native path to them, so a file-only filter would have hidden most installed applications. Native drops and drag-out are handled entirely by these adapters, with the window's built-in framework drag-drop handling switched off, so no unvalidated path list reaches IPC.

Native handoff path projection is explicitly lexical. Existing provider resolution may inspect ownership markers, so it remains in workers that access storage. Explicit imports also defer source scanning to the bounded operation workers; queue submission must not recursively prepare a folder while holding the workspace lock. Recovery must distinguish a pending scan from a completed empty plan.

## Alternatives considered

- **Per-file native icon lookup or thumbnails** adds unpredictable storage work to a defining fast path; use deferred bundled file-type artwork.
- **A single clipboard crate using Linux data-control protocols** needs compositor-specific support unsuitable for an ordinary windowed application; use existing GTK on Linux.
- **Desktop-owned copy/move loops** would bypass conflicts, undo, headless proof and provider policy; use core's operation engine.
- **Treat drag delivery as completed movement** cannot prove destination persistence; export copy intent and leave source deletion to verified operations.

## Consequences

### Positive

Navigation remains independent of metadata/native handoffs. Shared queue behavior and exact path validation remain testable without a GUI.

### Negative

Native adapters require per-platform compilation and interoperability checks. Bundled icons identify file types rather than each user's associated application.

### Neutral

Remote files are exportable only where a provider exposes an OS path, such as an OS-mounted SMB share. No implicit download, permission change or elevation is added.

## References

- [Change proposal](../../openspec/changes/archive/2026-09-05-desktop-file-tools/proposal.md)
- [Microsoft shell clipboard formats](https://learn.microsoft.com/en-us/windows/win32/shell/clipboard)
- [AppKit pasteboard](https://developer.apple.com/documentation/appkit/nspasteboard)
- [Wayland clipboard crate guidance](https://docs.rs/wl-clipboard-rs/latest/wl_clipboard_rs/)
