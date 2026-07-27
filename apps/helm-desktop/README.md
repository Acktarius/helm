# `helm-desktop`

Helm's desktop shell: a Tauri window over the headless core.

## What it is today: a navigator, not a file manager

Everything you can do here **reads**. Navigate, sort, filter, select, open
tabs, switch panes — all of it through `helm-api`, none of it touching a byte
on disk.

**There is no copy, move, delete or rename.** Those arrive with the operation
engine in Phase 3A-ii. `F5`, `F6`, `F7`, `F8`, `Shift+F4`, `Shift+F6`,
`Delete` and `Shift+Delete` are not bound to anything, and pressing them does
nothing at all — the key falls through to the browser like any other unhandled
key.

That absence is deliberate and is enforced by tests (`tests/no_write_path.rs`),
not just intended. Shipping controls that look live and aren't is worse than
shipping none: a user who believes F5 copied something has lost data they
think they have. The status bar says so in the window, too, rather than
leaving it to this file.

## Running it

```bash
# once, and whenever the frontend changes
cd apps/helm-desktop/frontend && npm ci && npm run build

# then, from the repo root
cargo run -p helm-desktop -- /some/directory     # defaults to the working directory
```

`cargo build` works **without** Node: `build.rs` writes a placeholder page
when `frontend/dist` is missing, so a contributor working on `helm-vfs` never
has to install a JavaScript toolchain. The placeholder is an error page
telling you what to run — if you see it, the frontend was not built.

## Layout

| Path | Role |
| ---- | ---- |
| `src/state.rs` | the one `Workspace`, and the lock around it |
| `src/bridge.rs` | the only place the renderer meets the core — forwards, never decides |
| `src/events.rs` | pumping core's invalidation events to the webview |
| `src/webkit.rs` | the Linux blank-window workaround |
| `capabilities/` | what the window is permitted to ask of the shell |
| `frontend/` | the SolidJS app; its API types are **generated** from `helm-api`'s schema snapshot |

## Two things that will bite you

**The window renders nothing on Linux.** WebKitGTK can come up with the
process alive, no error, and no window ever mapped. The shell sets
`WEBKIT_DISABLE_DMABUF_RENDERER=1` at startup to avoid it (and says so on
stderr). If you set that variable yourself, the shell leaves your value alone.

**The frontend's types are generated, not written.** They come from
`crates/helm-api/src/snapshots/…​.snap` on every build. If the Rust API
changes without the snapshot being updated, `cargo test` fails first; if the
snapshot changes, the frontend stops compiling until it agrees. Do not
hand-edit `frontend/src/generated/`.
