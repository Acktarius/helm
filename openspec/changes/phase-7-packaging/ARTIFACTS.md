# Phase 7 packaging — local artifact notes (tasks 1.1–1.3)

Recorded from a Linux host during implementer verification. Full contributor
docs land later in `docs/packaging.md` (task 3.1). Do not treat this file as
the long-term packaging guide.

## Command used

From `apps/helm-desktop` (Tauri config root):

```bash
# Frontend must be built first (or rely on beforeBuildCommand).
npm --prefix frontend ci
npm --prefix frontend run build

# CLI via npm (cargo tauri not installed globally on this host).
# Skip beforeBuildCommand when dist/ is already fresh.
#
# Linux packaging deps observed:
# - WebKitGTK 4.1 (already present for desktop builds)
# - patchelf on PATH (AppImage); installed user-local when apt sudo unavailable
# - APPIMAGELAUNCHER_DISABLE=1 when AppImageLauncher intercepts linuxdeploy
export PATH="$HOME/.local/bin:$PATH"
export APPIMAGELAUNCHER_DISABLE=1
export APPIMAGE_EXTRACT_AND_RUN=1
npm exec --yes --package=@tauri-apps/cli@2 -- \
  tauri build --bundles deb,appimage --ci \
  --config '{"build":{"beforeBuildCommand":""}}'
```

Default `beforeBuildCommand` in `tauri.conf.json` is
`npm --prefix frontend ci && npm --prefix frontend run build` and expects cwd
to be `apps/helm-desktop`. Invoking the CLI via `npm exec` from a nested
`frontend/` cwd makes that prefix resolve to `frontend/frontend` and fail.

## Where artifacts land

Tauri writes under Cargo’s release target dir, then `bundle/`:

| Kind | Relative path under `CARGO_TARGET_DIR` (or `target/` at repo root) |
| ---- | ----------------------------------------------------------------- |
| Binary | `release/helm-desktop` |
| Debian | `release/bundle/deb/Helm_0.1.0_amd64.deb` |
| AppImage | `release/bundle/appimage/Helm_0.1.0_amd64.AppImage` |
| Windows MSI | `release/bundle/msi/…` (Windows hosts / CI only) |
| macOS app | `release/bundle/macos/Helm.app` (macOS hosts / CI only) |
| macOS dmg | `release/bundle/dmg/…` (macOS hosts / CI only) |

On this verification host, `CARGO_TARGET_DIR` was redirected to a sandbox
cache, so the concrete paths were:

- Deb (produced, ~7.8 MiB): `/tmp/cursor-sandbox-cache/ba83d8d6a361f8399f6cda39f16bc986/cargo-target/release/bundle/deb/Helm_0.1.0_amd64.deb`
- AppImage (expected path; bundling failed on this host — see below):
  `…/cargo-target/release/bundle/appimage/Helm_0.1.0_amd64.AppImage`
- Without a custom target dir, the same paths are under the workspace
  `target/release/bundle/…`.

### AppImage failure on this host

`tauri build --bundles appimage` compiled and prepared `Helm.AppDir`, then
failed at linuxdeploy:

```text
failed to bundle project: `failed to run linuxdeploy`
# verbose:
terminate called after throwing an instance of 'std::logic_error'
  what():  subprocess failed (exit code 127)
```

Contributing factors observed:

1. **AppImageLauncher** (`/usr/bin/AppImageLauncher`) intercepted
   `linuxdeploy-plugin-appimage.AppImage` during the first attempt and hung
   until killed. Retries used `APPIMAGELAUNCHER_DISABLE=1` /
   `APPIMAGE_EXTRACT_AND_RUN=1`.
2. After that, linuxdeploy still exits with subprocess **127** while loading
   plugins from `~/.cache/tauri/` (gtk/gstreamer plugins found; failure before
   a successful AppImage write).

Deb packaging completed without icons missing — icons are sufficient for the
Linux bundler path that succeeded.

## Config / icons gates

```bash
bash openspec/changes/phase-7-packaging/scripts/assert-bundle-config.sh
# expect: BUNDLE_CONFIG_OK
```

## Release workflow gate

```bash
bash openspec/changes/phase-7-packaging/scripts/assert-release-workflow.sh
# expect: RELEASE_WORKFLOW_OK
```

Optional signing secret names: see `SECRETS.md` in this change directory
(promoted into `docs/packaging.md` in task 3.1).

## Notes

- `bundle.targets` includes `appimage`, `deb`, `msi`, `app`, `dmg`. On Linux,
  only AppImage and deb are produced; other targets are for matching OS/CI.
- Builds are unsigned until signing secrets exist (see `SECRETS.md`).
- Icon set generated with `tauri icon` from an upscaled copy of the prior
  `icons/icon.png` (`icons/app-icon-1024.png` kept as regeneration source).
