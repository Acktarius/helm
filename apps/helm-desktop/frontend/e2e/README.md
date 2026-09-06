# Playwright smoke (helm-desktop)

Thin e2e against the **real** Tauri / WebKitGTK webview via
`tauri-plugin-playwright` (Cargo feature `e2e-testing`) and
`@srsholmes/tauri-playwright`.

## Prerequisites

| Tool | Notes |
| ---- | ----- |
| **Node** | `>=22 <23` (see parent `package.json` `engines`) |
| **npm** | used by this package (`npm ci`) |
| **Rust / cargo** | build `helm-desktop` with `--features e2e-testing` |
| **DISPLAY** | a real X11/Wayland display, **or** `xvfb-run` on headless CI |
| **Playwright browsers** | Chromium for the test runner host (see below) |
| **Native drag fixtures** | Linux X11 (`DISPLAY`), `/usr/bin/python3`, `libX11`, `libXtst`, `xwininfo`, and `xprop`; ordinary smoke remains independent of these helpers |

`xvfb-run` is optional locally when `DISPLAY` is already set. CI (task 4.1)
should wrap the smoke under `xvfb-run`.

## One-time setup

```bash
cd apps/helm-desktop/frontend
npm ci
npx playwright install chromium
# Linux CI / headless hosts may also need OS deps:
#   npx playwright install-deps chromium
```

Build the frontend assets (required — otherwise the webview shows
`helm-frontend-not-built` and the smoke fails closed), then rebuild the
desktop binary so Tauri embeds the new `frontend/dist`:

```bash
npm run build
# from repo root — must rebuild after frontend changes (assets are baked in)
cargo build -p helm-desktop --features e2e-testing --release
```

## Run the smoke

```bash
cd apps/helm-desktop/frontend
npm run test:e2e
# or:
npx playwright test -c e2e/playwright.config.ts
```

Optional: point at a prebuilt binary with `HELM_DESKTOP_BIN=/path/to/helm-desktop`.

The smoke creates a temp fixture directory (≥3 files), isolates
`HELM_SESSION_FILE` / `HELM_QUEUE_DIR` / `HELM_SETTINGS_FILE` /
`HELM_HOTLIST_FILE`, waits up to ~45s for `/tmp/helm-playwright.sock`, attaches
in tauri mode, asserts dual panes + rows, presses Tab, and kills the process in
`afterAll`.

The drag and undo suites use real XTest mouse/key input through
`helpers/nativePointer.py`, restricted to the fixture process's own GTK window.
They do not synthesize HTML `DragEvent` objects. The helper keeps native mouse
ownership between begin/over/drop phases and releases it on test teardown.
Run those targets on X11 (or Xvfb); this harness does not claim native Windows
or macOS runtime coverage.

The V2-b release checks use the same exact binary with stronger isolated
fixtures. `v2-b-workflows.spec.ts` runs the complete pointer-driven and
keyboard-only daily workflows; `live-keymap-help.spec.ts` proves the full live
Palette/Help registry, real Settings rebind, routed entry points, suppression,
and focus restoration.

The network share acceptance uses the existing networking autorun fixture with
fake mount/disconnect services in the real native process. After the frontend
and `--features e2e-testing --release` build above, run from the repository root:

```bash
bash apps/helm-desktop/frontend/e2e/run-network-share-controls.sh
```

The script refuses an existing Playwright socket. Each spec owns its process,
session, settings, saved connections, queue and temporary files; cleanup stops
only that process and removes only its fixture directory. No real NAS is used.
The new share test records a native screenshot and Connect/Actions bounding
boxes under Playwright's test results, and checks native listing markers.
For a deliberate failure check, set `HELM_NETWORK_EXPECTED_MARKER=wrong-marker`
on the command; the default expected Storage marker is `storage-marker.txt`.
This optional test-only variable changes the expected evidence, never app state.
These checks prove fixture-backed product wiring, not live NAS authentication or native
OS enumeration/unmount support. Keyboard input uses synthetic handlers through the
shim; default browser Enter activation is not tested natively. Direct DOM clicks and
source/controller tests cover the action route.

## Deterministic visual comparison (workspace-visual-foundation)

`visual-reference-capture.spec.ts` is the deterministic visual harness: a
pinned 16-entry project + backup fixture (`helpers/visualFixture.ts`), pure
per-region comparison math (`helpers/visualDiff.ts`, unit-tested), and ffmpeg
PNG IO plus environment/binary verification (`helpers/visualCapture.ts`). It
calibrates color tolerances from repeated captures of the unchanged product,
proves a 4px-shifted region is rejected, and writes diagnostic (not
accepted-golden) baselines and evidence under
`design/workspace-refresh/evidence/workspace-visual-foundation/`. The binary
must be rebuilt after `npm run build`; the spec fails closed when the binary
does not embed the current hashed dist assets.

## Failure modes (no false green)

| Condition | Outcome |
| --------- | ------- |
| Socket never appears | clear timeout error (includes stderr if the process died) |
| Placeholder frontend | assertion fails on `helm-frontend-not-built` |
| Empty panes | visibility / count assertions fail |
| Attach hang | Playwright + socket waits are bounded (~45–90s) |
