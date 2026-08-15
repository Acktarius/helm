#!/usr/bin/env python3
"""Drive the real TUI Alt+F1 locations path through the shared PTY harness."""

from __future__ import annotations

import importlib.util
import sys
import tempfile
from pathlib import Path


REPO_ROOT = Path(__file__).resolve().parents[4]
HARNESS = REPO_ROOT / "openspec/changes/archive/2026-08-13-v2-c-tui-shell-foundation/scripts/e2e_tui_shell.py"


def load_harness():
    spec = importlib.util.spec_from_file_location("helm_tui_pty_harness", HARNESS)
    if spec is None or spec.loader is None:
        raise AssertionError(f"cannot load PTY harness: {HARNESS}")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def main() -> int:
    harness = load_harness()
    binary = harness.resolve_binary(sys.argv[1] if len(sys.argv) > 1 else "target/debug/helm-tui")
    with tempfile.TemporaryDirectory(prefix="helm-tui-drive-space-") as tmp:
        base = Path(tmp)
        root = base / "fixture"
        queue = base / "queue"
        root.mkdir()
        queue.mkdir()
        (root / "marker.txt").write_text("drive-space", encoding="utf-8")
        tui = harness.TuiProcess(binary, root, queue, base / "settings.toml")
        succeeded = False
        try:
            tui.wait_screen("initial listing", lambda text: "marker.txt" in text)
            tui.send(b"\x1b[1;3P")
            tui.wait_screen(
                "Alt+F1 locations capacity",
                lambda text: "Locations" in text and "free of" in text,
            )
            tui.send(b"\x1b")
            tui.wait_screen("locations picker dismissal", lambda text: "marker.txt" in text)
            tui.quit_cleanly()
            succeeded = True
        finally:
            if not succeeded:
                tui.cleanup_after_failure()
            tui.close_fd()
    print("DRIVE_SPACE_TUI_OK")
    return 0


if __name__ == "__main__":
    try:
        raise SystemExit(main())
    except (AssertionError, OSError) as error:
        print(f"DRIVE_SPACE_TUI_FAILURE: {error}", file=sys.stderr)
        raise SystemExit(1)
