#!/usr/bin/env bash
# R9 spike runner. One command, from a clean checkout, to a number.
#
#   ./run.sh                 # interactive: opens a window, press Run
#   ./run.sh --auto          # unattended: runs, prints R9_RESULT, exits
#   ./run.sh --auto wayland  # force the Wayland/GTK backend
#   ./run.sh --auto x11      # force X11 even inside a Wayland session
#
# Measure BOTH display servers. R9 names Wayland compositing as a distinct
# risk from X11, and WebKitGTK behaves differently under each.
set -euo pipefail
cd "$(dirname "$0")"

AUTO=0
BACKEND=""
for arg in "$@"; do
  case "$arg" in
    --auto)  AUTO=1 ;;
    wayland) export GDK_BACKEND=wayland ;;
    x11)     export GDK_BACKEND=x11 ;;
    *) echo "usage: $0 [--auto] [x11|wayland]" >&2; exit 2 ;;
  esac
done

VIRT="$(systemd-detect-virt 2>/dev/null || echo none)"
echo "== environment =="
echo "  virt:     $VIRT"
echo "  session:  ${XDG_SESSION_TYPE:-unknown}  GDK_BACKEND=${GDK_BACKEND:-<default>}"
echo "  gpu:      $(lspci 2>/dev/null | grep -iE 'vga|3d' | head -1 | cut -d: -f3- | sed 's/^ //' || echo unknown)"
echo "  webkit:   $(pkg-config --modversion webkit2gtk-4.1 2>/dev/null || echo 'NOT FOUND')"
echo

if [ "$VIRT" != "none" ]; then
  cat >&2 <<'WARN'
!! This is a VIRTUAL MACHINE. The numbers will NOT answer R9.
!! R9 asks whether WebKitGTK composites acceptably on real GPUs. A virtualized
!! adapter has no acceleration, so a slow result implicates the VM and a fast
!! one says nothing about NVIDIA or Wayland. Run this on bare metal.
WARN
  echo >&2
fi

echo "== building frontend =="
npm install --silent
npm run build --silent

echo "== building app (release) =="
( cd src-tauri && cargo build --release )
BIN=src-tauri/target/release/r9-webview-fps

# Deliberately NOT setting WEBKIT_DISABLE_DMABUF_RENDERER here. On some
# driver/compositor combinations WebKitGTK renders nothing at all without it —
# the window never even maps — and whether that workaround is *needed* is
# itself an R9 finding. Masking it in the runner would hide the fragility the
# spike exists to characterise. If you get a blank or absent window, re-run
# with the variable set and record that you had to.
if [ "$AUTO" = "1" ]; then
  echo
  echo "== running (unattended) =="
  echo "   If this hangs with no window, WebKitGTK failed to map. Retry with:"
  echo "     WEBKIT_DISABLE_DMABUF_RENDERER=1 $0 --auto ${GDK_BACKEND:-}"
  echo "   and note in your result that the workaround was required."
  echo
  R9_AUTORUN=1 exec "$BIN"
else
  echo
  echo "== launching =="
  echo "Press Run. Results appear bottom-right and print here as R9_RESULT."
  echo
  exec "$BIN"
fi
