## Why

V2-b still lacks its promised F1 reference generated from the active keymap, so users cannot inspect the commands and bindings Helm is actually running without opening the editor or trusting static docs. The slice also needs one final exact-release proof that its daily workflow is reachable through pointer surfaces and through the keyboard before V2-b can close.

## What Changes

- Add a real `ui.help_open` command, bound to F1 in the default keymap and successful through the headless command path.
- Add a read-only Help dialog that loads every live command and binding, searches title/id/category/chords, groups results clearly, and reports unbound commands honestly.
- Route F1, the palette, and the function-key-bar menu through the existing desktop gateway and overlay router; suppress workspace chords while Help is open and restore pane focus on close.
- Project function-key menu titles from the live registry instead of hardcoding Help or the existing items.
- Prove live rebinding, all-command coverage, search, semantics, dismissal, and focus in the exact packaged WebKit binary.
- Add chained pointer-driven and keyboard-only WebKit workflows for navigate → filter → select → copy → rename → view → find, asserting durable filesystem and visible product effects.
- Update user documentation and mark V2-b complete only after both acceptance paths pass.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `command-registry`: register the transport-neutral `ui.help_open` UI entry command and headless no-op behavior.
- `keymap`: bind F1 to Help in the shipped default map and guard the live binding.
- `desktop-discoverability`: add the searchable live-keymap Help surface and live-registry function-menu projection.
- `desktop-shell`: route and suppress the Help overlay through the existing gateway/overlay lifecycle with focus restoration.
- `desktop-playwright`: prove Help and the final pointer/keyboard V2-b workflows against the packaged release webview.
- `user-docs`: document Help, the active-keymap contract, and the completed V2-b acceptance status.

## Impact

The command catalog, default keymap data, snapshots, and CLI registry coverage gain one additive no-argument command. The desktop gains a small pure Help model, native dialog component, shell routing/state, existing-token styles, fn-bar menu projection changes, and real-WebKit coverage. The frontend API shape, operation engine, listing model, settings schema, dependencies, and direct command boundary do not change.

## Decision record

No ADR — non-architectural change
