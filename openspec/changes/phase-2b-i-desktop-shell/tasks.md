## 1. Shell process and the IPC bridge

- [x] 1.1 Turn `apps/helm-desktop` into a Tauri 2 app: manifest, config, icons, and a window that opens — replacing the two-line stub
- [x] 1.2 Hold one `helm_core::Workspace` in Tauri managed state, opened at a root the shell chooses; nothing else in the process owns core state
- [x] 1.3 Expose `handle_command` and `handle_query` across the bridge in one clearly named module, forwarding only — no product behaviour, so the R9 escape hatch stays cheap
- [x] 1.4 Set `WEBKIT_DISABLE_DMABUF_RENDERER=1` on Linux before the webview is created, unless the environment already sets it; test both branches
- [x] 1.5 Test that every exposed IPC entry point forwards to an API command or query, so a future addition cannot quietly grow behaviour in the bridge

## 2. Frontend skeleton and design tokens

- [x] 2.1 Vite + SolidJS app under `apps/helm-desktop/frontend`, built by Tauri's `beforeBuildCommand` so one command builds the app and no bundle is checked in
- [x] 2.2 Design-token layer (spacing, type scale, colour roles) as CSS custom properties — structure only; polished light/dark themes are 2B-ii, but retrofitting the structure is what the plan warns against
- [x] 2.3 Pin the Node toolchain and commit a lockfile; the build must fail loudly rather than resolve differently on another machine

## 3. The virtualized panel

- [x] 3.1 Port the virtualized list from `spikes/r9-webview-fps`, replacing its synthetic fixture with `Query::ListWindow` against the real workspace
- [x] 3.2 Request only viewport + bounded overscan, and re-request on scroll; assert the rows-per-query count is a function of viewport size, not directory size
- [x] 3.3 Test that a 100k-entry directory and a 10-entry one transfer the same number of rows per query at equal viewport size
- [x] 3.4 Render cursor and per-entry selection from what core reports, computing neither locally
- [x] 3.5 Test that the cursor still marks the same entry after a sort changes the order

## 4. Panes, tabs, and the active-pane model

- [x] 4.1 Render two panes, each with its own tab set, addressed by the API's opaque identifiers rather than by path
- [x] 4.2 Track exactly one active pane; dispatch commands to its active tab
- [x] 4.3 Test that a navigation command applies to the active pane only, and that switching panes retargets it
- [x] 4.4 Test that tabs are independent — one tab navigating leaves the others' directories, cursors and selections alone

## 5. Keymap wiring

- [x] 5.1 Serialise key events into chord strings and resolve them through core; the frontend maps no keys itself
- [x] 5.2 Handle the pending-prefix state core reports, so multi-key chords work in the UI
- [x] 5.3 Dispatch the resolved command id, and do nothing visible for an unbound chord
- [x] 5.4 Test — by inspecting the rendering layer — that it contains no mapping from keys to commands
- [x] 5.5 Measure per-keystroke resolution cost; if it is visible, record it as an R2 finding and fix it at the boundary rather than by caching a keymap in the frontend

## 6. Events and invalidation

- [x] 6.1 Subscribe to `ListingUpdated` and re-query the affected tab; never accept row content over the event channel
- [x] 6.2 Test that a directory changing under a displayed pane refreshes it
- [x] 6.3 Test that a missed event is recoverable — re-querying yields current state with nothing reachable only through the event stream

## 7. Write operations stay visibly absent

- [x] 7.1 Confirm write bindings resolve in core but reach no engine, and that the shell does not present them as having succeeded
- [x] 7.2 Test that pressing a write binding modifies nothing on disk
- [x] 7.3 State in the shell's own documentation that this slice is a navigator, not yet a file manager, and why

## 8. Acceptance run

- [x] 8.1 Autorun mode: open, drive a **scripted** interaction, measure, print a machine-readable line, exit — no human at the keyboard, so results compare across machines
- [x] 8.2 Always-on structural assertions: a window rendered, a full window of rows populated, windowed queries inside the R2 roundtrip budget
- [x] 8.3 Enforce the 60 fps frame budget only where the environment declares the hardware trustworthy, following the `HELM_BENCH_MULTIPLIER` precedent; measure and report everywhere regardless
- [x] 8.4 Mark timing figures as unenforced in the output when the host is not declared trustworthy, so a number cannot later be quoted without its caveat
- [x] 8.5 Test that a shell which renders nothing **fails** the run rather than reporting an empty success — the exact WebKitGTK failure mode R9 found

## 9. CI and integrity

- [ ] 9.1 Add the Node toolchain and the frontend build to CI; the desktop app builds on all three OSes
- [ ] 9.2 Run the acceptance run in CI with structural assertions enforced and timing unenforced, since no runner has trustworthy graphics
- [ ] 9.3 Settle `apps/helm-desktop`'s coverage policy explicitly — a floor, or a stated exemption with its reason — rather than silently inheriting the "empty shell" exemption it no longer qualifies for
- [ ] 9.4 Full workspace suite, clippy `-D warnings`, `cargo fmt --check` still green with the new crate wired in

## 10. Documentation and risk register

- [ ] 10.1 Update `docs/running-helm.md`: how to build and run the desktop shell, what works, and what does not yet
- [ ] 10.2 Record the WebKitGTK blank-window failure and its workaround in troubleshooting, where a user who sees nothing will look
- [ ] 10.3 Update R9 in `docs/MVP-PLAN.md`: still **open**, with the reason no development-machine measurement can close it, and what would
- [ ] 10.4 Record any API gap found while building the shell as a finding — the most valuable possible output of this change, and the thing least likely to survive if left unwritten

## 11. Product loop acceptance

- [ ] 11.1 Author `e2e.json` steps driving the shell end to end: build it, run the acceptance mode, confirm it rendered a full window and reported roundtrips inside budget
- [ ] 11.2 Run `forge e2e run` and confirm green — the change's product-loop gate
