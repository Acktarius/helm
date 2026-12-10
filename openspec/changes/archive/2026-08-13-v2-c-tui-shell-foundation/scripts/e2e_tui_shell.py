#!/usr/bin/env python3
"""Dependency-free PTY acceptance driver for the real helm-tui binary."""

from __future__ import annotations

import argparse
import json
import os
import re
import select
import shutil
import signal
import struct
import subprocess
import sys
import tempfile
import time
from pathlib import Path


PROBE_OK = "TUI_PTY_PROBE_OK"
SHELL_OK = "TUI_SHELL_OK"


class Screen:
    """Small VT screen model covering the control sequences ratatui emits."""

    CSI = re.compile(r"\x1b\[([0-9;?]*)([ -/]?)([@-~])")

    def __init__(self, rows: int, cols: int) -> None:
        self.resize(rows, cols)

    def resize(self, rows: int, cols: int) -> None:
        old = getattr(self, "cells", [])
        self.rows, self.cols = rows, cols
        self.cells = [[" "] * cols for _ in range(rows)]
        for y, row in enumerate(old[:rows]):
            self.cells[y][: min(cols, len(row))] = row[:cols]
        self.x = min(getattr(self, "x", 0), cols - 1)
        self.y = min(getattr(self, "y", 0), rows - 1)

    def clear(self) -> None:
        self.cells = [[" "] * self.cols for _ in range(self.rows)]
        self.x = self.y = 0

    def feed(self, text: str) -> None:
        i = 0
        while i < len(text):
            ch = text[i]
            if ch == "\x1b":
                if i + 1 < len(text) and text[i + 1] == "]":
                    end = text.find("\x07", i + 2)
                    if end < 0:
                        end = text.find("\x1b\\", i + 2)
                        i = len(text) if end < 0 else end + 2
                    else:
                        i = end + 1
                    continue
                match = self.CSI.match(text, i)
                if match:
                    self._csi(match.group(1), match.group(3))
                    i = match.end()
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
                self.x = min(self.cols - 1, self.x + 1)
            i += 1

    def _csi(self, raw: str, final: str) -> None:
        values = [int(v) if v else 0 for v in raw.lstrip("?").split(";")]
        n = values[0] if values and values[0] else 1
        if final in ("H", "f"):
            row = values[0] if values and values[0] else 1
            col = values[1] if len(values) > 1 and values[1] else 1
            self.y, self.x = min(self.rows - 1, row - 1), min(self.cols - 1, col - 1)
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
            elif mode == 1:
                self.cells[self.y][: self.x + 1] = [" "] * (self.x + 1)
            else:
                self.cells[self.y][self.x :] = [" "] * (self.cols - self.x)

    def text(self) -> str:
        return "\n".join("".join(row).rstrip() for row in self.cells)


class TuiProcess:
    def __init__(self, binary: Path, root: Path, queue: Path, settings: Path) -> None:
        import pty

        self.rows, self.cols = 28, 100
        master, slave = pty.openpty()
        self.master = master
        self._set_size(slave, self.rows, self.cols)
        env = os.environ.copy()
        env.update(
            {
                "HELM_QUEUE_DIR": str(queue),
                "HELM_SETTINGS_FILE": str(settings),
                "HOME": str(root.parent / "home"),
                "XDG_CONFIG_HOME": str(root.parent / "xdg-config"),
                "XDG_DATA_HOME": str(root.parent / "xdg-data"),
                "XDG_CACHE_HOME": str(root.parent / "xdg-cache"),
                "TERM": "xterm-256color",
                "COLORTERM": "truecolor",
            }
        )
        for path in (env["HOME"], env["XDG_CONFIG_HOME"], env["XDG_DATA_HOME"], env["XDG_CACHE_HOME"]):
            Path(path).mkdir(parents=True, exist_ok=True)
        self.proc = subprocess.Popen(
            [str(binary), str(root)],
            stdin=slave,
            stdout=slave,
            stderr=slave,
            env=env,
            start_new_session=True,
            close_fds=True,
        )
        os.close(slave)
        os.set_blocking(master, False)
        self.raw = bytearray()
        self.screen = Screen(self.rows, self.cols)

    @staticmethod
    def _set_size(fd: int, rows: int, cols: int) -> None:
        import fcntl
        import termios

        fcntl.ioctl(fd, termios.TIOCSWINSZ, struct.pack("HHHH", rows, cols, 0, 0))

    def resize(self, rows: int, cols: int) -> None:
        self.rows, self.cols = rows, cols
        self._set_size(self.master, rows, cols)
        self.screen.resize(rows, cols)
        os.killpg(self.proc.pid, signal.SIGWINCH)

    def send(self, data: bytes) -> None:
        os.write(self.master, data)

    def send_and_wait_for_output(self, data: bytes, description: str, timeout: float = 3.0) -> None:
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
            self.screen.feed(chunk.decode("utf-8", errors="replace"))

    def wait_screen(self, description: str, predicate, timeout: float = 10.0) -> str:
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


def wait_path(path: Path, expected: bytes, tui: TuiProcess, timeout: float = 10.0) -> None:
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        tui.drain()
        if path.is_file() and path.read_bytes() == expected:
            return
        if tui.proc.poll() is not None:
            break
    tui.fail(f"destination bytes did not become {expected!r}: {path}")


def terminal_job(queue: Path) -> tuple[int, str] | None:
    journal = queue / "queue.jsonl"
    if not journal.is_file():
        return None
    found = None
    for line in journal.read_text(encoding="utf-8").splitlines():
        try:
            record = json.loads(line)
        except json.JSONDecodeError:
            continue
        terminal = record.get("Terminal") if isinstance(record, dict) else None
        if isinstance(terminal, dict):
            found = (int(terminal["job"]), str(terminal["state"]))
    return found


def left_pane(text: str) -> str:
    """The active left half at the workflow's 100-column dual layout."""
    return "\n".join(line[:50] for line in text.splitlines())


def wait_terminal(queue: Path, tui: TuiProcess, timeout: float = 10.0) -> tuple[int, str]:
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        tui.drain()
        state = terminal_job(queue)
        if state is not None:
            return state
        if tui.proc.poll() is not None:
            break
    tui.fail("durable queue journal never recorded a terminal state")
    raise AssertionError("unreachable")


def probe(binary: Path) -> None:
    with tempfile.TemporaryDirectory(prefix="helm-tui-probe-") as tmp:
        base = Path(tmp)
        root, queue = base / "fixture", base / "queue"
        root.mkdir()
        queue.mkdir()
        (root / "probe-alpha.txt").write_text("alpha", encoding="utf-8")
        (root / "probe-beta.log").write_text("beta", encoding="utf-8")
        tui = TuiProcess(binary, root, queue, base / "settings.toml")
        succeeded = False
        try:
            tui.wait_screen("initial real-directory render", lambda s: "probe-alpha.txt" in s and "probe-beta.log" in s)
            tui.resize(20, 60)
            tui.wait_screen("narrow active-pane render", lambda s: "[L active]" in s and "[R]" not in s)
            tui.quit_cleanly()
            succeeded = True
        finally:
            if not succeeded:
                tui.cleanup_after_failure()
            tui.close_fd()
    print(PROBE_OK)


def full(binary: Path) -> None:
    with tempfile.TemporaryDirectory(prefix="helm-tui-e2e-") as tmp:
        base = Path(tmp)
        root, queue = base / "fixture", base / "queue"
        source_dir, destination_dir = root / "src-zone", root / "dst-zone"
        source_dir.mkdir(parents=True)
        destination_dir.mkdir()
        queue.mkdir()
        payload = b"helm-tui-product-loop\x00exact-bytes\n"
        (source_dir / "payload.bin").write_bytes(payload)
        (destination_dir / "payload.bin").write_bytes(b"old-destination")
        (root / "filter-match.txt").write_text("match", encoding="utf-8")
        (root / "filter-miss.log").write_text("miss", encoding="utf-8")

        tui = TuiProcess(binary, root, queue, base / "settings.toml")
        succeeded = False
        try:
            tui.wait_screen("wide dual-pane fixture", lambda s: "[L active]" in s and "[R]" in s and "filter-match.txt" in s)

            tui.send(b"\x06")
            tui.wait_screen("Ctrl+F editor", lambda s: "Filter [editing]" in s)
            tui.send(b"filter-match")
            tui.wait_screen(
                "live filtered subset",
                lambda s: "filter-match.txt" in left_pane(s)
                and "filter-miss.log" not in left_pane(s)
                and "1 matches" in s,
            )
            tui.send(b"\x1b")
            tui.wait_screen("cleared filter", lambda s: "filter-miss.log" in s and "Filter: off" in s)

            tui.resize(20, 60)
            tui.wait_screen("narrow active-only shell", lambda s: "[L active]" in s and "[R]" not in s)
            tui.resize(28, 100)
            tui.wait_screen("restored dual shell", lambda s: "[L active]" in s and "[R]" in s)

            # Directories sort first: Home names dst-zone, then Enter opens it.
            tui.send(b"\x1b[H\r")
            tui.wait_screen(
                "left destination directory",
                lambda s: "/dst-zone" in left_pane(s) and "payload.bin" in left_pane(s),
            )

            # On the untouched right pane src-zone is the second directory.
            tui.send(b"\t")
            tui.wait_screen("right pane active", lambda s: "[R active]" in s)
            tui.send(b"\x1b[H\x1b[B\r")
            tui.wait_screen(
                "right source directory",
                lambda s: "/src-zone" in s and "payload.bin" in s,
            )

            tui.send_and_wait_for_output(b"\x1b[2~", "Insert selected the source")
            tui.send(b"\x1b[15~")
            tui.wait_screen(
                "automatic parked conflict prompt",
                lambda s: "Conflict:" in s and "payload.bin" in s and "[WAITING]" in s,
            )
            tui.send(b"\x1b")
            tui.wait_screen("dismissed conflict prompt", lambda s: "Conflict:" not in s and "[WAITING]" in s)

            tui.send(b"\x1bOQ")
            tui.wait_screen(
                "F2 full Jobs panel with actual parked job",
                lambda s: "Jobs" in s and "#job 1 copy [WAITING]" in s and "[L active]" not in s,
            )
            tui.send(b"o")

            wait_path(destination_dir / "payload.bin", payload, tui)
            job, state = wait_terminal(queue, tui)
            if job != 1 or state != "Completed":
                tui.fail(f"unexpected durable terminal record: job={job}, state={state}")
            tui.wait_screen("completed job panel", lambda s: "#job 1 copy [DONE]" in s)
            tui.quit_cleanly()
            succeeded = True
        finally:
            if not succeeded:
                tui.cleanup_after_failure()
            tui.close_fd()
    print(SHELL_OK)


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--probe", action="store_true")
    parser.add_argument("--self-test", action="store_true")
    parser.add_argument("binary", nargs="?", default="target/release/helm-tui")
    args = parser.parse_args()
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
        print(f"TUI_E2E_FAILURE: {error}", file=sys.stderr)
        raise SystemExit(1)
