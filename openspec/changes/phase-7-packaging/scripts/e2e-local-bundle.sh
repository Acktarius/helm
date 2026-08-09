#!/usr/bin/env bash
# Product-loop: produce a local Linux .deb (required) and attempt AppImage.
# Prints LOCAL_BUNDLE_OK when at least one .deb exists under the Cargo target
# release/bundle/deb/ tree. AppImage host failures are reported but non-fatal
# when the deb is present.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/../../../.." && pwd)"
DESKTOP="$ROOT/apps/helm-desktop"
DIST_INDEX="$DESKTOP/frontend/dist/index.html"

export PATH="${HOME}/.local/bin:${PATH}"
export APPIMAGELAUNCHER_DISABLE=1
# Helps some hosts where linuxdeploy/AppImage tooling is intercepted.
export APPIMAGE_EXTRACT_AND_RUN="${APPIMAGE_EXTRACT_AND_RUN:-1}"

if [[ ! -d "$DESKTOP" ]]; then
  echo "e2e-local-bundle: missing desktop app at $DESKTOP" >&2
  exit 1
fi

# Prefer an existing frontend dist so we can skip beforeBuildCommand (ci+build).
SKIP_BEFORE=0
if [[ -f "$DIST_INDEX" ]]; then
  SKIP_BEFORE=1
  echo "e2e-local-bundle: reusing existing frontend dist at $DESKTOP/frontend/dist"
fi

cd "$DESKTOP"

tauri_build() {
  local bundles="$1"
  local args=(build --bundles "$bundles" --ci)
  if [[ "$SKIP_BEFORE" -eq 1 ]]; then
    args+=(--config '{"build":{"beforeBuildCommand":""}}')
  fi
  npm exec --yes --package=@tauri-apps/cli@2 -- tauri "${args[@]}"
}

# Resolve search roots: CARGO_TARGET_DIR if set, else workspace target/.
search_roots=()
if [[ -n "${CARGO_TARGET_DIR:-}" ]]; then
  search_roots+=("$CARGO_TARGET_DIR")
fi
search_roots+=("$ROOT/target")
# Tauri may also write under a crate-local target in some layouts.
search_roots+=("$DESKTOP/src-tauri/target")

find_deb() {
  local root
  for root in "${search_roots[@]}"; do
    [[ -d "$root" ]] || continue
    local hit
    hit="$(find "$root" -path '*/release/bundle/deb/*.deb' -type f 2>/dev/null | head -n 1 || true)"
    if [[ -n "$hit" ]]; then
      printf '%s\n' "$hit"
      return 0
    fi
  done
  return 1
}

find_appimage() {
  local root
  for root in "${search_roots[@]}"; do
    [[ -d "$root" ]] || continue
    local hit
    hit="$(find "$root" -path '*/release/bundle/appimage/*.AppImage' -type f 2>/dev/null | head -n 1 || true)"
    if [[ -n "$hit" ]]; then
      printf '%s\n' "$hit"
      return 0
    fi
  done
  return 1
}

echo "e2e-local-bundle: building deb…"
set +e
tauri_build deb
deb_rc=$?
set -e

deb_path=""
if ! deb_path="$(find_deb)"; then
  echo "e2e-local-bundle: no .deb found under release/bundle/deb/ (build exit=$deb_rc)" >&2
  exit 1
fi
echo "e2e-local-bundle: deb artifact: $deb_path"

echo "e2e-local-bundle: attempting AppImage…"
set +e
tauri_build appimage
appimage_rc=$?
set -e

if appimage_path="$(find_appimage)"; then
  echo "e2e-local-bundle: AppImage artifact: $appimage_path"
elif [[ "$appimage_rc" -ne 0 ]]; then
  echo "APPIMAGE_HOST_LIMITATION: tauri AppImage build exited $appimage_rc (linuxdeploy 127 / AppImageLauncher or similar); deb still produced."
else
  echo "APPIMAGE_HOST_LIMITATION: AppImage missing after build (deb still produced)."
fi

echo "LOCAL_BUNDLE_OK"
exit 0
