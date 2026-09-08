# Helm app icon options

**Selected: Split H (2026-09-08).** The user approved it for the app and installers.
The shipping source is now [../app-icon.svg](../app-icon.svg); this directory
preserves the three candidate designs and their comparison exports.

Open [index.html](index.html) directly in a browser to compare all three candidates
on light and dark surfaces at actual pixel sizes. No server or network is needed.
The [preview screenshot](preview.png) shows the desktop comparison at 1440px.

1. **Split H** — blue and ice-blue file panes forming an H on navy.
2. **Navigator** — mint six-handle wheel with an H at its center on petrol.
3. **Wayfinder** — ivory folder and two-tone navigation needle on burnt orange.

These are editable vector implementations of the three image-generated concepts
shown in the conversation. Geometry and shading are simplified for small sizes;
the presentation captions and outside shadows are not part of the icons.
The candidate exports remain an exploration record; shipping assets are generated
from the canonical source as described in [packaging](../../../docs/packaging.md#app-icon).

Each named ZIP includes its SVG, nine transparent PNG sizes (16, 24, 32, 48, 64,
128, 256, 512, 1024), a Windows ICO, and a macOS ICNS. All artwork is local and
project-owned. PNGs are rendered from the sibling SVG with librsvg; native icon
containers embed those same PNGs. No external imagery or fonts are used.

Rebuild from the repository root with Python 3 and `rsvg-convert` installed:

```sh
python3 design/identity/app-icon-options/build.py
```

This is an asset comparison, so the CLI product loop and Rust checks are not
applicable. Verification completed: SVG parsing; all nine PNG dimensions and alpha;
ICO directory entries and embedded payloads; ICNS lengths and PNG chunks; ZIP
integrity; image and download paths. Chromium checks passed at 320, 390, 920, and
1440px with all images loaded, no horizontal overflow, and keyboard access to
downloads. Desktop and phone screenshots were visually inspected. The preview
screenshot is a Chromium capture of `index.html`, not an image-generated asset.
Native OS installation has not been tested; check it when the chosen candidate
is integrated into the desktop bundle.
