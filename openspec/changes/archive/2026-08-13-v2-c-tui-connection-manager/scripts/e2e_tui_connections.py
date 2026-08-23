#!/usr/bin/env python3
"""Dependency-free PTY acceptance driver for helm-tui saved connections."""

from __future__ import annotations

import argparse
import base64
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
from typing import Callable


CONNECTIONS_OK = "TUI_CONNECTIONS_OK"
CTRL_P = b"\x10"
F3 = b"\x1bOR"


class Screen:
    """Small streaming VT screen model covering the sequences ratatui emits."""

    CSI = re.compile(r"\x1b\[([0-9;?]*)([ -/]?)([@-~])")

    def __init__(self, rows: int, cols: int) -> None:
        self.x = self.y = 0
        self.pending = ""
        self.decoder = codecs.getincrementaldecoder("utf-8")(errors="replace")
        self.rows, self.cols = rows, cols
        self.cells = [[" "] * cols for _ in range(rows)]

    def clear(self) -> None:
        self.cells = [[" "] * self.cols for _ in range(self.rows)]
        self.x = self.y = 0

    def feed_bytes(self, data: bytes, final: bool = False) -> None:
        self.feed(self.decoder.decode(data, final=final))

    def feed(self, text: str) -> None:
        text = self.pending + text
        self.pending = ""
        index = 0
        while index < len(text):
            character = text[index]
            if character == "\x1b":
                if index + 1 >= len(text):
                    self.pending = text[index:]
                    break
                if text[index + 1] == "]":
                    bell = text.find("\x07", index + 2)
                    terminator = text.find("\x1b\\", index + 2)
                    endings = [end for end in (bell, terminator) if end >= 0]
                    if not endings:
                        self.pending = text[index:]
                        break
                    end = min(endings)
                    index = end + (1 if end == bell else 2)
                    continue
                if text[index + 1] == "[":
                    end = index + 2
                    while end < len(text) and not "@" <= text[end] <= "~":
                        end += 1
                    if end >= len(text):
                        self.pending = text[index:]
                        break
                    match = self.CSI.fullmatch(text[index : end + 1])
                    if match:
                        self._csi(match.group(1), match.group(3))
                    index = end + 1
                    continue
                index += 2
                continue
            if character == "\r":
                self.x = 0
            elif character == "\n":
                self.y = min(self.rows - 1, self.y + 1)
            elif character == "\b":
                self.x = max(0, self.x - 1)
            elif character >= " ":
                if self.x < self.cols and self.y < self.rows:
                    self.cells[self.y][self.x] = character
                self.x = min(self.cols - 1, self.x + 1)
            index += 1

    def _csi(self, raw: str, final: str) -> None:
        values = [int(value) if value else 0 for value in raw.lstrip("?").split(";")]
        count = values[0] if values and values[0] else 1
        if final in ("H", "f"):
            row = values[0] if values and values[0] else 1
            col = values[1] if len(values) > 1 and values[1] else 1
            self.y = min(self.rows - 1, row - 1)
            self.x = min(self.cols - 1, col - 1)
        elif final == "A":
            self.y = max(0, self.y - count)
        elif final == "B":
            self.y = min(self.rows - 1, self.y + count)
        elif final == "C":
            self.x = min(self.cols - 1, self.x + count)
        elif final == "D":
            self.x = max(0, self.x - count)
        elif final == "G":
            self.x = min(self.cols - 1, count - 1)
        elif final == "d":
            self.y = min(self.rows - 1, count - 1)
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


def isolated_env(base: Path) -> dict[str, str]:
    env = os.environ.copy()
    paths = {
        "HELM_CONNECTIONS_FILE": base / "connections.toml",
        "HELM_SFTP_KNOWN_HOSTS": base / "known_hosts",
        "HELM_QUEUE_DIR": base / "queue",
        "HELM_SETTINGS_FILE": base / "settings.toml",
        "HELM_KEYMAP_FILE": base / "keymap.toml",
        "HOME": base / "home",
        "XDG_CONFIG_HOME": base / "xdg-config",
        "XDG_DATA_HOME": base / "xdg-data",
        "XDG_CACHE_HOME": base / "xdg-cache",
    }
    env.update({name: str(path) for name, path in paths.items()})
    env.update(
        {
            "HELM_FAKE_CREDENTIALS": "1",
            "TERM": "xterm-256color",
            "COLORTERM": "truecolor",
        }
    )
    for name in ("HOME", "XDG_CONFIG_HOME", "XDG_DATA_HOME", "XDG_CACHE_HOME"):
        Path(env[name]).mkdir(parents=True, exist_ok=True)
    Path(env["HELM_QUEUE_DIR"]).mkdir(parents=True, exist_ok=True)
    Path(env["HELM_SETTINGS_FILE"]).write_text("", encoding="utf-8")
    Path(env["HELM_KEYMAP_FILE"]).write_text("", encoding="utf-8")
    return env


class SftpFixture:
    def __init__(self, cli: Path) -> None:
        self.proc = subprocess.Popen(
            [str(cli), "sftp-fixture"],
            stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT,
            text=True,
            start_new_session=True,
        )
        assert self.proc.stdout is not None
        deadline = time.monotonic() + 15.0
        lines: list[str] = []
        ready = ""
        while time.monotonic() < deadline:
            readable, _, _ = select.select([self.proc.stdout], [], [], 0.1)
            if readable:
                line = self.proc.stdout.readline()
                if line:
                    lines.append(line)
                    if line.startswith("SFTP_FIXTURE "):
                        ready = line
                        break
            if self.proc.poll() is not None:
                break
        if not ready:
            self.close()
            raise AssertionError("SFTP fixture did not become ready: " + "".join(lines))
        fields = dict(item.split("=", 1) for item in ready.split()[1:])
        self.host = fields["host"]
        self.port = int(fields["port"])
        self.user = fields["user"]
        self.password = fields["password"]
        self.marker = fields["marker"]
        self.root = Path(fields["root"])

    def close(self) -> None:
        if self.proc.poll() is None:
            os.killpg(self.proc.pid, signal.SIGTERM)
            try:
                self.proc.wait(timeout=2)
            except subprocess.TimeoutExpired:
                os.killpg(self.proc.pid, signal.SIGKILL)
                self.proc.wait(timeout=2)


class TuiProcess:
    def __init__(self, binary: Path, root: Path, env: dict[str, str]) -> None:
        self.rows, self.cols = 28, 110
        master, slave = pty.openpty()
        self.master = master
        fcntl.ioctl(slave, termios.TIOCSWINSZ, struct.pack("HHHH", self.rows, self.cols, 0, 0))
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
        self.sent: list[bytes] = []
        self.screen = Screen(self.rows, self.cols)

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
        readable, _, _ = select.select([self.master], [], [], timeout)
        if not readable:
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
        timeout: float = 15.0,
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
        tail = bytes(self.raw[-5000:]).decode("utf-8", errors="replace")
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

    def close(self, succeeded: bool) -> None:
        if not succeeded and self.proc.poll() is None:
            os.killpg(self.proc.pid, signal.SIGTERM)
            try:
                self.proc.wait(timeout=2)
            except subprocess.TimeoutExpired:
                os.killpg(self.proc.pid, signal.SIGKILL)
                self.proc.wait(timeout=2)
        os.close(self.master)


def executable(value: str) -> Path:
    path = Path(value).resolve()
    if not path.is_file() or not os.access(path, os.X_OK):
        raise AssertionError(f"binary is not executable: {path}")
    return path


def open_manager(tui: TuiProcess) -> None:
    tui.send(CTRL_P)
    tui.wait_screen(
        "Ctrl+P command palette",
        lambda text: "Command Palette" in text and "Open Connection Manager" in text,
    )
    tui.send(b"Open Connection Manager")
    tui.wait_screen(
        "filtered manager command",
        lambda text: "Filter: Open Connection Manager" in text
        and "Open Connection Manager" in text,
    )
    tui.send(b"\r")
    tui.wait_screen("saved connection manager", lambda text: "Saved Connections" in text)


def changed_key(known_hosts: Path) -> None:
    fields = known_hosts.read_text(encoding="utf-8").strip().split()
    if len(fields) != 3:
        raise AssertionError(f"unexpected known_hosts line: {fields!r}")
    decoded = bytearray(base64.b64decode(fields[2], validate=True))
    decoded[-1] ^= 1
    fields[2] = base64.b64encode(decoded).decode("ascii")
    known_hosts.write_text(" ".join(fields) + "\n", encoding="utf-8")


def assert_secret_free(path: Path, secret: str, nickname: str) -> None:
    contents = path.read_text(encoding="utf-8")
    assert nickname in contents, "saved nickname missing from connections TOML"
    assert secret not in contents, "password leaked into connections TOML"
    assert "password" not in contents.lower(), "connections TOML grew a password field"


def viewer_payload(screen: str) -> bytes:
    """Return the exact visible bytes inside the full-viewer border."""
    lines = screen.splitlines()
    try:
        top = next(index for index, line in enumerate(lines) if line.startswith("┌") and "Viewer" in line)
    except StopIteration as error:
        raise AssertionError("viewer border was not visible") from error
    rows: list[str] = []
    for line in lines[top + 1 :]:
        if line.startswith("└"):
            break
        if not line.startswith("│") or not line.endswith("│"):
            raise AssertionError(f"unexpected viewer row: {line!r}")
        rows.append(line[1:-1].rstrip(" "))
    else:
        raise AssertionError("viewer closing border was not visible")

    if rows and rows[0].startswith("text / "):
        size_match = re.search(r"\| ([0-9]+) bytes$", rows[0])
        if size_match is None:
            raise AssertionError(f"unexpected viewer metadata: {rows[0]!r}")
        content: list[str] = []
        for row in rows[1:]:
            match = re.fullmatch(r"[0-9]+: (.*)", row)
            if match is None:
                break
            content.append(match.group(1))
        payload = "\n".join(content).encode("utf-8")
        expected_size = int(size_match.group(1))
        assert len(payload) == expected_size, (
            "visible viewer payload length differs from viewer metadata: "
            f"expected={expected_size} actual={len(payload)}"
        )
        return payload

    return "\n".join(row for row in rows if row).encode("utf-8")


def assert_file_bytes(path: Path, expected: bytes, description: str) -> None:
    actual = path.read_bytes()
    assert actual == expected, (
        f"{description}: {path} changed\nexpected={expected!r}\nactual={actual!r}"
    )


def pane_surface(screen: str) -> str:
    """Keep pane chrome and rows, excluding status/error lines below it."""
    lines = screen.splitlines()
    for index, line in enumerate(lines):
        if line.startswith("└") and "[L active]" in line:
            return "\n".join(lines[: index + 1])
    raise AssertionError("active-pane closing border was not visible")


def self_test() -> None:
    screen = Screen(4, 20)
    screen.feed_bytes(b"alpha\x1b[2;1Hbeta\x1b[2Jomega", final=True)
    assert screen.text().splitlines()[0] == "omega"
    exact_viewer = "\n".join(
        (
            "┌ Viewer ─────┐",
            "│e2e-ok       │",
            "└─────────────┘",
        )
    )
    extra_viewer = exact_viewer.replace("e2e-ok", "e2e-ok-extra")
    assert viewer_payload(exact_viewer) == b"e2e-ok"
    assert viewer_payload(extra_viewer) != b"e2e-ok"
    projected_viewer = "\n".join(
        (
            "┌ Viewer ───────────────────┐",
            "│text / utf-8 | /remote.txt | 6 bytes│",
            "│1: e2e-ok                  │",
            "│                           │",
            "└───────────────────────────┘",
        )
    )
    assert viewer_payload(projected_viewer) == b"e2e-ok"
    pane_screen = "┌ /remote ┐┌ /local ┐\n└ [L active] ┘└ [R] ┘\nstatus one"
    assert pane_surface(pane_screen) == "┌ /remote ┐┌ /local ┐\n└ [L active] ┘└ [R] ┘"
    with tempfile.TemporaryDirectory(prefix="helm-tui-connections-self-test-") as tmp:
        base = Path(tmp)
        env = isolated_env(base)
        isolated = (
            "HELM_CONNECTIONS_FILE",
            "HELM_SFTP_KNOWN_HOSTS",
            "HELM_QUEUE_DIR",
            "HELM_SETTINGS_FILE",
            "HELM_KEYMAP_FILE",
            "HOME",
            "XDG_CONFIG_HOME",
            "XDG_DATA_HOME",
            "XDG_CACHE_HOME",
        )
        assert all(env[name].startswith(tmp) for name in isolated)
        known_hosts = Path(env["HELM_SFTP_KNOWN_HOSTS"])
        blob = base64.b64encode(b"ssh-ed25519-test-key").decode("ascii")
        known_hosts.write_text(f"[127.0.0.1]:22 ssh-ed25519 {blob}\n", encoding="utf-8")
        before = known_hosts.read_bytes()
        assert_file_bytes(known_hosts, before, "unchanged known-hosts self-test")
        changed_key(known_hosts)
        assert known_hosts.read_bytes() != before


def workflow(tui: TuiProcess, fixture: SftpFixture, env: dict[str, str]) -> None:
    nickname = "fixture-nas"
    connections = Path(env["HELM_CONNECTIONS_FILE"])
    known_hosts = Path(env["HELM_SFTP_KNOWN_HOSTS"])
    tui.wait_screen(
        "isolated local panes",
        lambda text: "[L active]" in text and "local-only.txt" in text,
    )
    open_manager(tui)
    tui.wait_screen(
        "fresh empty manager",
        lambda text: "No saved connections" in text and "[n] New" in text,
    )

    tui.send(b"n")
    tui.wait_screen("new connection form", lambda text: "New Connection" in text)
    form = (
        nickname.encode()
        + b"\t"
        + fixture.host.encode()
        + b"\t\x7f\x7f"
        + str(fixture.port).encode()
        + b"\t"
        + fixture.user.encode()
        + b"\r"
    )
    tui.send(form)
    tui.wait_screen(
        "saved secret-free connection",
        lambda text: nickname in text
        and f"{fixture.host}:{fixture.port}" in text
        and "[disconnected]" in text
        and "[no credential]" in text,
    )
    assert_secret_free(connections, fixture.password, nickname)

    tui.send(b"c")
    tui.wait_screen(
        "first-time password prompt",
        lambda text: f"Password for {nickname}:" in text and "Enter Connect" in text,
    )
    tui.send(fixture.password.encode() + b"\r")
    tui.wait_screen(
        "typed first-seen key prompt",
        lambda text: f"First-seen host key for {fixture.host}:{fixture.port}" in text
        and "Y Accept and retry" in text,
    )
    tui.send(b"y")
    tui.wait_screen(
        "automatically opened remote pane",
        lambda text: "[L active]" in text
        and fixture.marker in text
        and "Saved Connections" not in text,
        timeout=20.0,
    )
    assert known_hosts.is_file() and known_hosts.stat().st_size > 0
    assert_secret_free(connections, fixture.password, nickname)

    tui.send_and_wait_for_output(b"\x1b[H", "Home selected the remote fixture row")
    tui.send(F3)
    viewer = tui.wait_screen(
        "remote fixture bytes in real viewer",
        lambda text: "Viewer" in text and fixture.marker in text and "e2e-ok" in text,
    )
    fixture_bytes = (fixture.root / fixture.marker).read_bytes()
    actual_viewer_bytes = viewer_payload(viewer)
    assert actual_viewer_bytes == fixture_bytes, (
        "viewer payload differed from fixture bytes: "
        f"expected={fixture_bytes!r} actual={actual_viewer_bytes!r}"
    )
    tui.send(F3)
    tui.wait_screen("remote listing restored", lambda text: fixture.marker in text)

    open_manager(tui)
    tui.wait_screen(
        "queried connected credential state",
        lambda text: nickname in text
        and "[connected]" in text
        and "[credential]" in text,
    )
    tui.send(b"x")
    tui.wait_screen(
        "queried disconnected state",
        lambda text: nickname in text and "[disconnected]" in text and "[credential]" in text,
    )

    tui.send(b"\x1b")
    before_mismatch = tui.wait_screen(
        "pane surface before mismatch",
        lambda text: "[L active]" in text
        and fixture.marker in text
        and "local-only.txt" in text
        and "Saved Connections" not in text,
    )
    before_mismatch_panes = pane_surface(before_mismatch)
    open_manager(tui)
    tui.wait_screen(
        "disconnected saved entry before mismatch",
        lambda text: nickname in text and "[disconnected]" in text,
    )

    changed_key(known_hosts)
    mismatch_known_hosts = known_hosts.read_bytes()
    tui.send(b"c")
    mismatch = tui.wait_screen(
        "changed-key refusal",
        lambda text: f"Host key mismatch for {fixture.host}:{fixture.port}" in text,
    )
    if "Accept" in mismatch or "retry" in mismatch:
        tui.fail("host-key mismatch exposed an accept route")
    tui.send(b"y")
    still_mismatch = tui.wait_screen(
        "mismatch ignores acceptance key",
        lambda text: "Host key mismatch" in text and "No accept action" in text,
    )
    if "Y Accept" in still_mismatch:
        tui.fail("mismatch accepted production Y input")
    assert_file_bytes(
        known_hosts,
        mismatch_known_hosts,
        "known-hosts after ignored mismatch acceptance",
    )
    assert_secret_free(connections, fixture.password, nickname)

    tui.send(b"\x1b")
    tui.wait_screen(
        "mismatch dismissed to disconnected saved entry",
        lambda text: nickname in text
        and "[disconnected]" in text
        and "Host key mismatch" not in text,
    )
    tui.send(b"\x1b")
    after_mismatch = tui.wait_screen(
        "mismatch backed out without changing panes",
        lambda text: "[L active]" in text
        and "local-only.txt" in text
        and fixture.marker in text
        and "Saved Connections" not in text,
    )
    assert pane_surface(after_mismatch) == before_mismatch_panes, (
        "mismatch changed the production pane surface despite refusal"
    )
    open_manager(tui)
    tui.wait_screen(
        "mismatch left no connected remote location",
        lambda text: nickname in text and "[disconnected]" in text,
    )
    tui.send(b"d")
    tui.wait_screen("delete confirmation", lambda text: f"Delete {nickname}?" in text)
    tui.send(b"y")
    tui.wait_screen(
        "deleted lifecycle state",
        lambda text: "No saved connections" in text and nickname not in text,
    )
    assert nickname not in connections.read_text(encoding="utf-8")

    tui.send(b"\x1b")
    tui.wait_screen("manager closed", lambda text: "[L active]" in text and "Saved Connections" not in text)
    required = (CTRL_P, b"n", b"c", b"y", b"\x1b[H", F3, b"x", b"d", b"\x1b")
    assert all(any(key in payload for payload in tui.sent) for key in required), (
        "production key sequence was incomplete"
    )


def full(tui_binary: Path, cli_binary: Path) -> None:
    with tempfile.TemporaryDirectory(prefix="helm-tui-connections-e2e-") as tmp:
        base = Path(tmp)
        local_root = base / "local"
        local_root.mkdir()
        (local_root / "local-only.txt").write_text("local", encoding="utf-8")
        env = isolated_env(base)
        fixture = SftpFixture(cli_binary)
        tui = TuiProcess(tui_binary, local_root, env)
        succeeded = False
        try:
            workflow(tui, fixture, env)
            tui.quit_cleanly()
            succeeded = True
        finally:
            tui.close(succeeded)
            fixture.close()
    print(CONNECTIONS_OK)


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--self-test", action="store_true")
    parser.add_argument("binary", nargs="?", default="target/release/helm-tui")
    parser.add_argument("--fixture-binary", default="target/release/helm-cli")
    args = parser.parse_args()
    if args.self_test:
        self_test()
        return 0
    full(executable(args.binary), executable(args.fixture_binary))
    return 0


if __name__ == "__main__":
    try:
        raise SystemExit(main())
    except (AssertionError, OSError, subprocess.SubprocessError) as error:
        print(f"TUI_CONNECTIONS_FAILURE: {error}", file=sys.stderr)
        raise SystemExit(1)
