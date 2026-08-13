#!/usr/bin/env python3
"""Dependency-free PTY acceptance driver for the real helm-tui search workspace."""

from __future__ import annotations

import argparse
import codecs
import fcntl
import os
import pty
import re
import select
import signal
import struct
import subprocess
import sys
import tempfile
import termios
import time
from pathlib import Path
from typing import Callable, NamedTuple


PROBE_OK = "TUI_SEARCH_PROBE_OK"
SEARCH_OK = "TUI_SEARCH_OK"
ALT_F7 = b"\x1b[18;3~"
SHIFT_TAB = b"\x1b[Z"


class ScreenSnapshot(NamedTuple):
    cells: tuple[str, ...]
    styles: tuple[tuple[bool, ...], ...]
    cursor_x: int
    cursor_y: int
    pending: str
    active_reverse: bool


class Screen:
    """Small streaming VT screen model covering the sequences ratatui emits."""

    CSI = re.compile(r"\x1b\[([0-9;?]*)([ -/]?)([@-~])")

    def __init__(self, rows: int, cols: int) -> None:
        self.x = 0
        self.y = 0
        self.reverse = False
        self.pending = ""
        self.decoder = codecs.getincrementaldecoder("utf-8")(errors="replace")
        self.cells: list[list[str]] = []
        self.reverse_cells: list[list[bool]] = []
        self.resize(rows, cols)

    def resize(self, rows: int, cols: int) -> None:
        old_cells = self.cells
        old_styles = self.reverse_cells
        self.rows, self.cols = rows, cols
        self.cells = [[" "] * cols for _ in range(rows)]
        self.reverse_cells = [[False] * cols for _ in range(rows)]
        for y, row in enumerate(old_cells[:rows]):
            self.cells[y][: min(cols, len(row))] = row[:cols]
        for y, row in enumerate(old_styles[:rows]):
            self.reverse_cells[y][: min(cols, len(row))] = row[:cols]
        self.x = min(self.x, cols - 1)
        self.y = min(self.y, rows - 1)

    def clear(self) -> None:
        self.cells = [[" "] * self.cols for _ in range(self.rows)]
        self.reverse_cells = [[False] * self.cols for _ in range(self.rows)]
        self.x = self.y = 0

    def feed_bytes(self, data: bytes, final: bool = False) -> None:
        self.feed(self.decoder.decode(data, final=final))

    def feed(self, text: str) -> None:
        text = self.pending + text
        self.pending = ""
        i = 0
        while i < len(text):
            ch = text[i]
            if ch == "\x1b":
                if i + 1 >= len(text):
                    self.pending = text[i:]
                    break
                if text[i + 1] == "]":
                    bell = text.find("\x07", i + 2)
                    st = text.find("\x1b\\", i + 2)
                    endings = [end for end in (bell, st) if end >= 0]
                    if not endings:
                        self.pending = text[i:]
                        break
                    end = min(endings)
                    i = end + (1 if end == bell else 2)
                    continue
                if text[i + 1] == "[":
                    end = i + 2
                    while end < len(text) and not "@" <= text[end] <= "~":
                        end += 1
                    if end >= len(text):
                        self.pending = text[i:]
                        break
                    match = self.CSI.fullmatch(text[i : end + 1])
                    if match:
                        self._csi(match.group(1), match.group(3))
                    i = end + 1
                    continue
                i += 2
                continue
            if ch == "\r":
                self.x = 0
            elif ch == "\n":
                self.y = min(self.rows - 1, self.y + 1)
            elif ch == "\b":
                self.x = max(0, self.x - 1)
            elif ch >= " ":
                if self.x < self.cols and self.y < self.rows:
                    self.cells[self.y][self.x] = ch
                    self.reverse_cells[self.y][self.x] = self.reverse
                self.x = min(self.cols - 1, self.x + 1)
            i += 1

    def _csi(self, raw: str, final: str) -> None:
        values = [int(value) if value else 0 for value in raw.lstrip("?").split(";")]
        n = values[0] if values and values[0] else 1
        if final == "m":
            for value in values:
                if value in (0, 27):
                    self.reverse = False
                elif value == 7:
                    self.reverse = True
        elif final in ("H", "f"):
            row = values[0] if values and values[0] else 1
            col = values[1] if len(values) > 1 and values[1] else 1
            self.y = min(self.rows - 1, row - 1)
            self.x = min(self.cols - 1, col - 1)
        elif final == "A":
            self.y = max(0, self.y - n)
        elif final == "B":
            self.y = min(self.rows - 1, self.y + n)
        elif final == "C":
            self.x = min(self.cols - 1, self.x + n)
        elif final == "D":
            self.x = max(0, self.x - n)
        elif final == "G":
            self.x = min(self.cols - 1, n - 1)
        elif final == "d":
            self.y = min(self.rows - 1, n - 1)
        elif final == "J" and (not values or values[0] in (0, 2, 3)):
            self.clear()
        elif final == "K":
            mode = values[0] if values else 0
            if mode == 2:
                self.cells[self.y] = [" "] * self.cols
                self.reverse_cells[self.y] = [False] * self.cols
            elif mode == 1:
                self.cells[self.y][: self.x + 1] = [" "] * (self.x + 1)
                self.reverse_cells[self.y][: self.x + 1] = [False] * (self.x + 1)
            else:
                self.cells[self.y][self.x :] = [" "] * (self.cols - self.x)
                self.reverse_cells[self.y][self.x :] = [False] * (self.cols - self.x)

    def text(self) -> str:
        return "\n".join("".join(row).rstrip() for row in self.cells)

    def snapshot(self) -> ScreenSnapshot:
        return ScreenSnapshot(
            tuple("".join(row) for row in self.cells),
            tuple(tuple(row) for row in self.reverse_cells),
            self.x,
            self.y,
            self.pending,
            self.reverse,
        )

    def reverse_substring(self, needle: str) -> bool:
        for cells, styles in zip(self.cells, self.reverse_cells):
            line = "".join(cells)
            start = line.find(needle)
            if start >= 0 and all(styles[start : start + len(needle)]):
                return True
        return False

    def reversed_search_path(self) -> str | None:
        for cells, styles in zip(self.cells, self.reverse_cells):
            line = "".join(cells)
            marked = "".join(character if style else " " for character, style in zip(line, styles))
            match = re.search(r"(/\S+\.search)", marked)
            if match:
                return match.group(1)
        return None

    def visible_search_paths(self) -> tuple[str, ...]:
        return tuple(
            match.group(1)
            for row in self.cells
            if (match := re.search(r"(/\S+\.search)", "".join(row)))
        )


def isolated_env(base: Path, queue: Path, settings: Path) -> dict[str, str]:
    env = os.environ.copy()
    env.update(
        {
            "HELM_QUEUE_DIR": str(queue),
            "HELM_SETTINGS_FILE": str(settings),
            "HOME": str(base / "home"),
            "XDG_CONFIG_HOME": str(base / "xdg-config"),
            "XDG_DATA_HOME": str(base / "xdg-data"),
            "XDG_CACHE_HOME": str(base / "xdg-cache"),
            "TERM": "xterm-256color",
            "COLORTERM": "truecolor",
        }
    )
    for name in ("HOME", "XDG_CONFIG_HOME", "XDG_DATA_HOME", "XDG_CACHE_HOME"):
        Path(env[name]).mkdir(parents=True, exist_ok=True)
    return env


class TuiProcess:
    def __init__(self, binary: Path, root: Path, queue: Path, settings: Path) -> None:
        self.rows, self.cols = 28, 100
        self.root = root
        master, slave = pty.openpty()
        self.master = master
        self._set_size(slave, self.rows, self.cols)
        self.proc = subprocess.Popen(
            [str(binary), str(root)],
            stdin=slave,
            stdout=slave,
            stderr=slave,
            env=isolated_env(root.parent, queue, settings),
            start_new_session=True,
            close_fds=True,
        )
        os.close(slave)
        os.set_blocking(master, False)
        self.raw = bytearray()
        self.sent: list[bytes] = []
        self.screen = Screen(self.rows, self.cols)

    @staticmethod
    def _set_size(fd: int, rows: int, cols: int) -> None:
        fcntl.ioctl(fd, termios.TIOCSWINSZ, struct.pack("HHHH", rows, cols, 0, 0))

    def resize(self, rows: int, cols: int) -> None:
        self.rows, self.cols = rows, cols
        self._set_size(self.master, rows, cols)
        self.screen.resize(rows, cols)
        os.killpg(self.proc.pid, signal.SIGWINCH)

    def send(self, data: bytes) -> None:
        self.sent.append(data)
        os.write(self.master, data)

    def drain(self, timeout: float = 0.05) -> None:
        ready, _, _ = select.select([self.master], [], [], timeout)
        if not ready:
            return
        while True:
            try:
                chunk = os.read(self.master, 65536)
            except (BlockingIOError, OSError):
                break
            if not chunk:
                break
            self.raw.extend(chunk)
            self.screen.feed_bytes(chunk)

    def wait_screen(
        self,
        description: str,
        predicate: Callable[[str], bool],
        timeout: float = 10.0,
    ) -> str:
        deadline = time.monotonic() + timeout
        while time.monotonic() < deadline:
            self.drain()
            text = self.screen.text()
            if predicate(text):
                return text
            if self.proc.poll() is not None:
                break
        self.fail(f"timed out waiting for {description}")
        raise AssertionError("unreachable")

    def fail(self, message: str) -> None:
        tail = bytes(self.raw[-4000:]).decode("utf-8", errors="replace")
        raise AssertionError(
            f"{message}\n--- normalized screen ---\n{self.screen.text()}\n--- raw tail ---\n{tail}"
        )

    def quit_cleanly(self) -> None:
        self.send(b"q")
        deadline = time.monotonic() + 3.0
        while time.monotonic() < deadline and self.proc.poll() is None:
            self.drain()
        if self.proc.poll() != 0:
            self.fail(f"quit returned {self.proc.poll()}")

    def cleanup_after_failure(self) -> None:
        if self.proc.poll() is None:
            os.killpg(self.proc.pid, signal.SIGTERM)
            try:
                self.proc.wait(timeout=2)
            except subprocess.TimeoutExpired:
                os.killpg(self.proc.pid, signal.SIGKILL)
                self.proc.wait(timeout=2)

    def close_fd(self) -> None:
        os.close(self.master)


def resolve_binary(value: str) -> Path:
    binary = Path(value).resolve()
    if not binary.is_file() or not os.access(binary, os.X_OK):
        raise AssertionError(f"helm-tui binary is not executable: {binary}")
    return binary


def create_fixture(root: Path) -> None:
    for directory in (root, root / "nested-a", root / "nested-z"):
        directory.mkdir(parents=True, exist_ok=True)
        for index in range(14):
            (directory / f"page-{index:02d}.search").write_text(
                f"SEARCH_NEEDLE {directory.name} {index}\n", encoding="utf-8"
            )
        for index in range(2):
            (directory / f"feed-{index:02d}.search").write_text(
                f"SEARCH_NEEDLE feed {index}\n", encoding="utf-8"
            )
    (root / "not-a-hit.txt").write_text("noise\n", encoding="utf-8")


def assert_stream_splits(payload: bytes, hidden: str, visible: str) -> None:
    whole = Screen(6, 30)
    whole.feed_bytes(payload, final=True)
    expected = whole.snapshot()
    assert hidden not in whole.text()
    assert visible in whole.text()
    assert whole.reverse_substring(visible)
    for split in range(len(payload) + 1):
        split_screen = Screen(6, 30)
        split_screen.feed_bytes(payload[:split])
        split_screen.feed_bytes(payload[split:], final=True)
        assert split_screen.snapshot() == expected, f"stream split at byte {split}"
    bytewise = Screen(6, 30)
    for byte in payload:
        bytewise.feed_bytes(bytes([byte]))
    bytewise.feed_bytes(b"", final=True)
    assert bytewise.snapshot() == expected


def self_test() -> None:
    stream = b"alpha\x1b[2;1H\x1b[7mbeta\x1b[27m \xe8\b7\xaf\xe5\be\x84\x1b[4;1Homega"
    assert_stream_splits(stream, "never-present", "beta")
    assert_stream_splits(
        b"before\x1b]0;OSC_BEL_HIDDEN\x07\x1b[3;2H\x1b[7mafter-bel",
        "OSC_BEL_HIDDEN",
        "after-bel",
    )
    assert_stream_splits(
        b"before\x1b]2;OSC_ST_HIDDEN\x1b\\\x1b[4;2H\x1b[7mafter-st",
        "OSC_ST_HIDDEN",
        "after-st",
    )
    with tempfile.TemporaryDirectory(prefix="helm-tui-search-self-test-") as tmp:
        base = Path(tmp)
        root = base / "fixture"
        root.mkdir()
        create_fixture(root)
        assert len(list(root.rglob("*.search"))) == 48
        env = isolated_env(base, base / "queue", base / "settings.toml")
        assert all(env[name].startswith(tmp) for name in (
            "HELM_QUEUE_DIR", "HELM_SETTINGS_FILE", "HOME", "XDG_CONFIG_HOME",
        ))


def run_with_fixture(binary: Path, body: Callable[[TuiProcess], None]) -> None:
    with tempfile.TemporaryDirectory(prefix="helm-tui-search-e2e-") as tmp:
        base = Path(tmp)
        root, queue = base / "fixture", base / "queue"
        root.mkdir()
        queue.mkdir()
        create_fixture(root)
        tui = TuiProcess(binary, root, queue, base / "settings.toml")
        succeeded = False
        try:
            body(tui)
            tui.quit_cleanly()
            succeeded = True
        finally:
            if not succeeded:
                tui.cleanup_after_failure()
            tui.close_fd()


def probe(binary: Path) -> None:
    def exercise(tui: TuiProcess) -> None:
        tui.wait_screen("fixture pane", lambda text: "not-a-hit.txt" in text)
        tui.send(ALT_F7)
        tui.wait_screen(
            "real search form",
            lambda text: "[>] Name:" in text
            and "Content:" in text
            and f"Root: {tui.root}" in text,
        )
        tui.send(ALT_F7)
        tui.wait_screen("probe restored browse", lambda text: "[L active]" in text)

    run_with_fixture(binary, exercise)
    print(PROBE_OK)


def search_workflow(tui: TuiProcess) -> None:
    tui.wait_screen(
        "wide isolated fixture panes",
        lambda text: "[L active]" in text
        and "[R]" in text
        and "not-a-hit.txt" in text,
    )
    tui.send(ALT_F7)
    tui.wait_screen(
        "wide search form with active root",
        lambda text: "[>] Name:" in text
        and "[ ] Content:" in text
        and f"[ ] Root: {tui.root}" in text
        and "Ready · Enter to search" in text,
    )

    # Edit every field, including a Shift+Tab round-trip and restoration of Root.
    tui.send(b"*.search\tSEARCH_NEEDLE\t\x7fe" + SHIFT_TAB + b"\t\r")
    tui.wait_screen(
        "completed fixture-specific bounded results",
        lambda text: "Complete · 48 hits" in text
        and "page-00.search" in text
        and "not-a-hit.txt" not in text,
    )
    tui.send(b"\t")
    tui.wait_screen("results own focus", lambda text: "[>] Results" in text)

    first_highlight = tui.screen.reversed_search_path()
    assert first_highlight is not None
    tui.send(b"\x1b[B")
    tui.wait_screen(
        "Down moves the result highlight",
        lambda text: tui.screen.reversed_search_path() not in (None, first_highlight),
    )
    tui.send(b"\x1b[A")
    tui.wait_screen(
        "Up restores the first result highlight",
        lambda text: tui.screen.reversed_search_path() == first_highlight,
    )
    first_paths = tui.screen.visible_search_paths()
    assert len(first_paths) > 1

    tui.send(b"\x1b[6~")
    paged = tui.wait_screen(
        "second bounded result page",
        lambda text: "Complete · 48 hits" in text
        and tui.screen.reversed_search_path() is not None
        and tui.screen.reversed_search_path() != first_highlight
        and tui.screen.visible_search_paths() != first_paths,
    )
    assert "not-a-hit.txt" not in paged
    paged_highlight = tui.screen.reversed_search_path()
    assert paged_highlight is not None
    paged_paths = tui.screen.visible_search_paths()
    assert len(paged_paths) > 1

    tui.send(ALT_F7)
    tui.wait_screen(
        "hidden search restores panes",
        lambda text: "[L active]" in text
        and "[R]" in text
        and "Results" not in text
        and "not-a-hit.txt" in text,
    )
    late_match = tui.root / "late-48.search"
    late_match.write_text("SEARCH_NEEDLE added while search is hidden\n", encoding="utf-8")
    assert late_match.is_file(), "hidden-session fixture mutation must be observable"
    tui.send(ALT_F7)
    tui.wait_screen(
        "resumed page keeps accumulated search",
        lambda text: "[>] Results" in text
        and "Complete · 48 hits" in text
        and tui.screen.visible_search_paths() == paged_paths,
    )

    # Shift+Tab returns to Root; Enter explicitly restarts the same draft.
    tui.send(SHIFT_TAB + b"\r")
    tui.wait_screen(
        "explicit rerun discovers the hidden-time matching file",
        lambda text: "Complete · 49 hits" in text,
    )
    tui.send(b"\t")
    tui.wait_screen("rerun results own focus", lambda text: "[>] Results" in text)

    tui.resize(18, 60)
    tui.wait_screen(
        "narrow search retains controls and meaning",
        lambda text: "Name:" in text
        and "Content:" in text
        and "Root:" in text
        and "Results" in text
        and "Complete · 49 hits" in text,
    )
    tui.resize(28, 100)
    tui.wait_screen(
        "wide search restores page and controls",
        lambda text: "[>] Results" in text
        and "Complete · 49 hits" in text,
    )

    # End selects a known nested hit; Enter must land its parent/cursor through core.
    tui.send(b"\x1b[F")
    tui.wait_screen(
        "last nested result highlighted",
        lambda text: "Complete · 49 hits" in text
        and tui.screen.reversed_search_path() is not None,
    )
    jumped = Path(tui.screen.reversed_search_path() or "")
    assert jumped.suffix == ".search" and jumped.parent != tui.root
    tui.send(b"\r")
    tui.wait_screen(
        "jump landed nested parent and cursor",
        lambda text: "[L active]" in text
        and jumped.name in text
        and "Filter: off — 16 matches" in text
        and "Results" not in text,
    )
    tui.send(b"\x1bOR")
    tui.wait_screen(
        "F3 proves the core-landed cursor file",
        lambda text: "Viewer" in text and jumped.name in text and "[L active]" not in text,
    )
    tui.send(b"\x1bOR")
    tui.wait_screen(
        "cursor proof returns to landed pane",
        lambda text: "[L active]" in text and "Filter: off — 16 matches" in text,
    )

    # Rerun from the landed parent and feed its two compatible hits to the listbox.
    tui.send(ALT_F7)
    tui.wait_screen("second search draft", lambda text: "[>] Name:" in text)
    tui.send(b"feed-*.search\r\t\t\t")
    tui.wait_screen(
        "same-directory feed candidates",
        lambda text: "Complete · 2 hits" in text
        and "feed-00.search" in text
        and "feed-01.search" in text
        and "[>] Results" in text,
    )
    tui.send(b"f")
    tui.wait_screen(
        "feed produced core-owned selection",
        lambda text: "[L active]" in text
        and "* feed-00.search" in text
        and "* feed-01.search" in text
        and "Results" not in text,
    )

    # A fresh session is cancelled through Esc; the wrapper's unit seam checks NoFindSession.
    tui.send(ALT_F7)
    tui.wait_screen("cancel search draft", lambda text: "[>] Name:" in text)
    tui.send(b"page-*.search\r")
    tui.wait_screen("cancel search started", lambda text: "Complete · 14 hits" in text)
    tui.send(b"\x1b")
    tui.wait_screen(
        "Esc cleanup restored selected panes",
        lambda text: "[L active]" in text
        and "* feed-00.search" in text
        and "* feed-01.search" in text
        and "Results" not in text,
    )
    tui.send(ALT_F7)
    tui.wait_screen(
        "post-Esc reopen is a fresh draft rather than resumed results",
        lambda text: "[>] Name:" in text
        and "Ready · Enter to search" in text
        and "Complete · 14 hits" not in text
        and "page-00.search" not in text,
    )
    tui.send(ALT_F7)
    tui.wait_screen(
        "fresh draft hides back to selected panes before quit",
        lambda text: "[L active]" in text
        and "* feed-00.search" in text
        and "* feed-01.search" in text
        and "Ready · Enter to search" not in text,
    )

    required = [
        ALT_F7,
        SHIFT_TAB,
        b"\x1b[A",
        b"\x1b[B",
        b"\x1b[6~",
        b"\x1b[F",
        b"f",
        b"\x1b",
    ]
    assert all(any(key in payload for payload in tui.sent) for key in required), (
        f"missing production keys: {tui.sent!r}"
    )


def full(binary: Path) -> None:
    run_with_fixture(binary, search_workflow)
    print(SEARCH_OK)


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--probe", action="store_true")
    parser.add_argument("--self-test", action="store_true")
    parser.add_argument("binary", nargs="?", default="target/release/helm-tui")
    args = parser.parse_args()
    if args.self_test:
        self_test()
        return 0
    binary = resolve_binary(args.binary)
    if args.probe:
        probe(binary)
    else:
        full(binary)
    return 0


if __name__ == "__main__":
    try:
        raise SystemExit(main())
    except (AssertionError, OSError, subprocess.SubprocessError) as error:
        print(f"TUI_SEARCH_FAILURE: {error}", file=sys.stderr)
        raise SystemExit(1)
