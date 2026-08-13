#!/usr/bin/env python3
"""Dependency-free PTY acceptance driver for the real helm-tui viewer."""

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


PROBE_OK = "TUI_VIEWER_PROBE_OK"
VIEWER_OK = "TUI_VIEWER_OK"


class ScreenSnapshot(NamedTuple):
    cells: tuple[str, ...]
    styles: tuple[tuple[bool, ...], ...]
    cursor_x: int
    cursor_y: int
    pending: str
    active_reverse: bool


class Screen:
    """Small VT screen model covering the control sequences ratatui emits."""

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
        old = self.cells
        old_reverse = self.reverse_cells
        self.rows, self.cols = rows, cols
        self.cells = [[" "] * cols for _ in range(rows)]
        self.reverse_cells = [[False] * cols for _ in range(rows)]
        for y, row in enumerate(old[:rows]):
            self.cells[y][: min(cols, len(row))] = row[:cols]
        for y, row in enumerate(old_reverse[:rows]):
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
                if i + 1 < len(text) and text[i + 1] == "]":
                    bell = text.find("\x07", i + 2)
                    string_terminator = text.find("\x1b\\", i + 2)
                    ends = [end for end in (bell, string_terminator) if end >= 0]
                    if not ends:
                        self.pending = text[i:]
                        break
                    end = min(ends)
                    i = end + (1 if end == bell else 2)
                    continue
                if text[i + 1] == "[":
                    end = i + 2
                    while end < len(text) and not "@" <= text[end] <= "~":
                        end += 1
                    if end >= len(text):
                        self.pending = text[i:]
                        break
                    sequence = text[i : end + 1]
                    match = self.CSI.fullmatch(sequence)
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
            cells=tuple("".join(row) for row in self.cells),
            styles=tuple(tuple(row) for row in self.reverse_cells),
            cursor_x=self.x,
            cursor_y=self.y,
            pending=self.pending,
            active_reverse=self.reverse,
        )

    def reverse_substring(self, needle: str) -> bool:
        for cells, styles in zip(self.cells, self.reverse_cells):
            line = "".join(cells)
            start = line.find(needle)
            if start >= 0 and all(styles[start : start + len(needle)]):
                return True
        return False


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

    def send_and_wait_for_output(
        self, data: bytes, description: str, timeout: float = 3.0
    ) -> None:
        before = len(self.raw)
        self.send(data)
        deadline = time.monotonic() + timeout
        while time.monotonic() < deadline:
            self.drain()
            if len(self.raw) > before:
                return
            if self.proc.poll() is not None:
                break
        self.fail(f"no terminal output after {description}")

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
        text = self.screen.text()
        tail = bytes(self.raw[-4000:]).decode("utf-8", errors="replace")
        raise AssertionError(f"{message}\n--- normalized screen ---\n{text}\n--- raw tail ---\n{tail}")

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
    lines = ["VIEWER_TOP_ALPHA"]
    lines.extend(f"VIEWER_LINE_{index:04d} payload-{index:04d}" for index in range(1, 80))
    (root / "00-viewer-lines.txt").write_text("\n".join(lines) + "\n", encoding="utf-8")
    (root / "01-binary.bin").write_bytes(b"\x00\xffHELM_BINARY_MARKER\x10\x80\n")
    (root / "02-follow.txt").write_text("QUICK_FOLLOW_OMEGA\nsecond line\n", encoding="utf-8")


def assert_stream_splits(payload: bytes, hidden: str, visible: str) -> None:
    whole = Screen(6, 24)
    whole.feed_bytes(payload, final=True)
    expected = whole.snapshot()
    assert expected.cursor_x == whole.x
    assert expected.cursor_y == whole.y
    assert expected.pending == ""
    assert expected.active_reverse == whole.reverse
    assert hidden not in whole.text()
    assert visible in whole.text()
    assert whole.reverse_substring(visible)

    for split in range(len(payload) + 1):
        split_screen = Screen(6, 24)
        split_screen.feed_bytes(payload[:split])
        split_screen.feed_bytes(payload[split:], final=True)
        assert split_screen.snapshot() == expected, f"OSC stream split at byte {split}"

    bytewise = Screen(6, 24)
    for byte in payload:
        bytewise.feed_bytes(bytes([byte]))
    bytewise.feed_bytes(b"", final=True)
    assert bytewise.snapshot() == expected


def self_test() -> None:
    screen = Screen(4, 12)
    screen.feed("alpha\x1b[2;1Hbeta")
    assert screen.text().splitlines()[:2] == ["alpha", "beta"]
    screen.feed("\x1b[2Jomega")
    assert screen.text().splitlines()[0] == "omega"
    screen.resize(3, 5)
    assert screen.text().splitlines()[0] == "omega"

    stream = b"alpha\x1b[2;1H\x1b[7mbeta\x1b[27m \xe2\x86\x91\x1b[4;1Homega"
    whole = Screen(5, 16)
    whole.feed_bytes(stream, final=True)
    expected = whole.snapshot()
    for split in range(len(stream) + 1):
        split_screen = Screen(5, 16)
        split_screen.feed_bytes(stream[:split])
        split_screen.feed_bytes(stream[split:], final=True)
        assert split_screen.snapshot() == expected, f"stream split at byte {split}"
    bytewise = Screen(5, 16)
    for byte in stream:
        bytewise.feed_bytes(bytes([byte]))
    bytewise.feed_bytes(b"", final=True)
    assert bytewise.snapshot() == expected
    assert whole.reverse_substring("beta")

    assert_stream_splits(
        b"before\x1b]0;OSC_BEL_MUST_NOT_RENDER\x07\x1b[3;4H\x1b[7mafter-bel",
        "OSC_BEL_MUST_NOT_RENDER",
        "after-bel",
    )
    assert_stream_splits(
        b"before\x1b]2;OSC_ST_MUST_NOT_RENDER\x1b\\\x1b[4;2H\x1b[7mafter-st",
        "OSC_ST_MUST_NOT_RENDER",
        "after-st",
    )

    with tempfile.TemporaryDirectory(prefix="helm-tui-viewer-self-test-") as tmp:
        base = Path(tmp)
        root = base / "fixture"
        root.mkdir()
        create_fixture(root)
        assert "VIEWER_LINE_0079" in (root / "00-viewer-lines.txt").read_text(encoding="utf-8")
        assert (root / "01-binary.bin").read_bytes().startswith(b"\x00\xff")
        env = isolated_env(base, base / "queue", base / "settings.toml")
        assert env["HELM_QUEUE_DIR"].startswith(tmp)
        assert env["HELM_SETTINGS_FILE"].startswith(tmp)


def run_with_fixture(binary: Path, body: Callable[[TuiProcess], None]) -> None:
    with tempfile.TemporaryDirectory(prefix="helm-tui-viewer-e2e-") as tmp:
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
        tui.wait_screen(
            "wide real-directory render",
            lambda text: "[L active]" in text
            and "[R]" in text
            and "00-viewer-lines.txt" in text,
        )
        tui.resize(20, 60)
        tui.wait_screen(
            "narrow active-pane render",
            lambda text: "[L active]" in text and "[R]" not in text,
        )

    run_with_fixture(binary, exercise)
    print(PROBE_OK)


def viewer_workflow(tui: TuiProcess) -> None:
    fixture_names = ("00-viewer-lines.txt", "01-binary.bin", "02-follow.txt")
    tui.wait_screen(
        "wide dual-pane viewer fixture",
        lambda text: "[L active]" in text
        and "[R]" in text
        and all(name in text for name in fixture_names),
    )

    # Establish the first natural-sort file as the core cursor. F3 is xterm's SS3-R.
    tui.send_and_wait_for_output(b"\x1b[H", "Home established the first file cursor")
    tui.send(b"\x1bOR")
    tui.wait_screen(
        "F3 text viewer with fixture payload",
        lambda text: "Viewer" in text
        and "text / utf-8" in text
        and "VIEWER_TOP_ALPHA" in text
        and "[L active]" not in text,
    )

    tui.send(b"\x1b[6~")
    tui.wait_screen(
        "fresh bounded page after viewer PageDown",
        lambda text: "Viewer" in text
        and "VIEWER_LINE_0022" in text
        and "VIEWER_TOP_ALPHA" not in text,
    )

    tui.send(b"h")
    tui.wait_screen(
        "fresh hex mode at reset offset",
        lambda text: "hex |" in text
        and "00-viewer-lines.txt" in text
        and "56 49 45 57 45 52" in text
        and "VIEWER_LINE_0022" not in text,
    )

    tui.send(b"\x1bOR")
    tui.wait_screen(
        "browse restored after viewer session cleanup",
        lambda text: "Viewer" not in text
        and "[L active]" in text
        and "[R]" in text
        and all(name in text for name in fixture_names),
    )

    # Make selection restoration observable, then turn quick view on through Ctrl+Q.
    tui.send(b"\x1b[2~")
    tui.wait_screen(
        "selected fixture recorded in pane state",
        lambda text: "* 00-viewer-lines.txt" in text,
    )
    tui.send(b"\x11")
    tui.wait_screen(
        "wide quick view in the inactive pane",
        lambda text: "Quick View" in text
        and "text / utf-8 lossy" in text
        and "01-binary.bin" in text
        and "HELM_BINARY_MARKER" in text
        and "[L active]" in text
        and "[R]" not in text,
    )

    tui.send(b"\x1b[B")
    tui.wait_screen(
        "quick view follows cursor from binary to distinct text fixture",
        lambda text: "Quick View" in text
        and "02-follow.txt" in text
        and "QUICK_FOLLOW_O" in text
        and "second line" in text,
    )

    tui.resize(20, 60)
    tui.wait_screen(
        "narrow quick view replaces the complete visible list",
        lambda text: "Quick View" in text
        and "QUICK_FOLLOW_O" in text
        and "[L active]" not in text
        and "[R]" not in text
        and "00-viewer-lines.txt" not in text,
    )
    tui.resize(28, 100)
    tui.wait_screen(
        "wide quick view returns to the inactive pane",
        lambda text: "Quick View" in text
        and "QUICK_FOLLOW_O" in text
        and "[L active]" in text
        and "[R]" not in text,
    )

    tui.send(b"\x11")
    tui.wait_screen(
        "quick view off restores both panes exactly",
        lambda text: "Quick View" not in text
        and "[L active]" in text
        and "[R]" in text
        and "* 00-viewer-lines.txt" in text
        and all(name in text for name in fixture_names)
        and text.count(str(tui.root)) >= 2
        and "QUICK_FOLLOW_O" not in text,
    )
    tui.send(b"\x1bOR")
    tui.wait_screen(
        "toggle-off restored the exact 02-follow cursor",
        lambda text: "Viewer" in text
        and "02-follow.txt" in text
        and "QUICK_FOLLOW_O" in text
        and "[L active]" not in text,
    )
    tui.send(b"\x1bOR")
    tui.wait_screen(
        "cursor-proof viewer closed through F3",
        lambda text: "Viewer" not in text
        and "[L active]" in text
        and "[R]" in text
        and "* 00-viewer-lines.txt" in text,
    )
    assert tui.sent[:5] == [b"\x1b[H", b"\x1bOR", b"\x1b[6~", b"h", b"\x1bOR"], (
        "full-view product keys must be Home, F3, PgDn, h, F3; "
        f"saw {tui.sent[:5]!r}"
    )


def full(binary: Path) -> None:
    run_with_fixture(binary, viewer_workflow)
    print(VIEWER_OK)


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
        print(f"TUI_VIEWER_FAILURE: {error}", file=sys.stderr)
        raise SystemExit(1)
