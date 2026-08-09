#!/usr/bin/env bash
# Assert helm-desktop Tauri bundle config matches the MVP installer matrix
# and that every path listed in bundle.icon exists on disk.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/../../../.." && pwd)"
CONF="$ROOT/apps/helm-desktop/tauri.conf.json"
ICONS_DIR="$ROOT/apps/helm-desktop/icons"

if [[ ! -f "$CONF" ]]; then
  echo "assert-bundle-config: missing $CONF" >&2
  exit 1
fi

# Required installer kinds for the desktop-packaging MVP matrix.
# macOS needs dmg and/or app (dmg implies .app on macOS hosts).
REQUIRED_TARGETS=(appimage deb msi)
REQUIRED_MACOS_ANY=(dmg app)

active="$(jq -r '.bundle.active' "$CONF")"
if [[ "$active" != "true" ]]; then
  echo "assert-bundle-config: bundle.active must be true (got: ${active})" >&2
  exit 1
fi

targets_json="$(jq -c '.bundle.targets // empty' "$CONF")"
if [[ -z "$targets_json" || "$targets_json" == "null" ]]; then
  echo "assert-bundle-config: bundle.targets is missing" >&2
  exit 1
fi

# Normalize: "all" satisfies every required target; otherwise expect an array.
has_target() {
  local needle="$1"
  if [[ "$targets_json" == '"all"' || "$targets_json" == "all" ]]; then
    return 0
  fi
  jq -e --arg t "$needle" '
    if type == "array" then index($t) != null
    elif . == "all" then true
    else false end
  ' <<<"$targets_json" >/dev/null
}

missing=()
for t in "${REQUIRED_TARGETS[@]}"; do
  if ! has_target "$t"; then
    missing+=("$t")
  fi
done
if ((${#missing[@]} > 0)); then
  echo "assert-bundle-config: bundle.targets missing: ${missing[*]} (got: ${targets_json})" >&2
  exit 1
fi

macos_ok=0
for t in "${REQUIRED_MACOS_ANY[@]}"; do
  if has_target "$t"; then
    macos_ok=1
    break
  fi
done
if [[ "$macos_ok" -ne 1 ]]; then
  echo "assert-bundle-config: bundle.targets must include dmg or app (got: ${targets_json})" >&2
  exit 1
fi

# Icon paths come from the config fixture — every listed file must exist.
mapfile -t icon_paths < <(jq -r '.bundle.icon[]?' "$CONF")
if ((${#icon_paths[@]} == 0)); then
  echo "assert-bundle-config: bundle.icon is empty" >&2
  exit 1
fi

for rel in "${icon_paths[@]}"; do
  # Paths in tauri.conf.json are relative to the desktop app root.
  abs="$ROOT/apps/helm-desktop/$rel"
  if [[ ! -f "$abs" ]]; then
    echo "assert-bundle-config: missing icon file listed in bundle.icon: $rel" >&2
    exit 1
  fi
done

# Bundlers need platform-native formats beyond a lone PNG/ICO.
# Derive presence from the on-disk icons directory + the config list.
icon_list_json="$(jq -c '.bundle.icon' "$CONF")"
has_icns="$(jq -e 'map(test("\\.icns$")) | any' <<<"$icon_list_json" >/dev/null && echo 1 || echo 0)"
has_ico="$(jq -e 'map(test("\\.ico$")) | any' <<<"$icon_list_json" >/dev/null && echo 1 || echo 0)"
has_png="$(jq -e 'map(test("\\.png$")) | any' <<<"$icon_list_json" >/dev/null && echo 1 || echo 0)"

if [[ "$has_icns" -ne 1 ]]; then
  echo "assert-bundle-config: bundle.icon must include an .icns path for macOS" >&2
  exit 1
fi
if [[ "$has_ico" -ne 1 ]]; then
  echo "assert-bundle-config: bundle.icon must include an .ico path for Windows" >&2
  exit 1
fi
if [[ "$has_png" -ne 1 ]]; then
  echo "assert-bundle-config: bundle.icon must include at least one .png path" >&2
  exit 1
fi

# Tauri's default icon set includes sized PNGs; require at least one sized name
# or icon.png plus icns/ico so Linux/desktop entry paths succeed.
if [[ ! -d "$ICONS_DIR" ]]; then
  echo "assert-bundle-config: missing icons directory $ICONS_DIR" >&2
  exit 1
fi

echo "BUNDLE_CONFIG_OK"
