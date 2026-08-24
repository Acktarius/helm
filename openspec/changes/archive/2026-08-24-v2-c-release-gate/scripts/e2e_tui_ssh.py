#!/usr/bin/env python3
"""Plain-SSH acceptance driver for the packaged static `helm-tui` binary.

Spins up a throwaway Alpine (glibc-free) sshd container with an ephemeral
host key and a generated, key-only client credential, drives the packaged
binary from the host through a genuine `ssh -tt` PTY session using the same
dependency-free VT `Screen` model the committed local PTY loops use
(`openspec/changes/archive/2026-08-13-v2-c-tui-shell-foundation/scripts/
e2e_tui_shell.py`), then reads the copy destination back over ssh and
asserts exact bytes. A dynamically linked binary cannot exec on the
glibc-free host, so the loop fails outright instead of merely mis-asserting
(Scenario "Packaging reality is enforced by the runtime").
"""

from __future__ import annotations

import argparse
import base64
import fcntl
import os
import pty
import re
import select
import shutil
import signal
import socket
import struct
import subprocess
import sys
import tempfile
import termios
import time
import uuid
from pathlib import Path

PROBE_OK = "TUI_SSH_PROBE_OK"
FULL_OK = "TUI_SSH_E2E_OK"

SSHD_IMAGE = "helm-tui-e2e-sshd:alpine"
CONTAINER_USER = "tester"
DEFAULT_PORT = 22422
FIXTURE_DIRNAME = "fixture"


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


def left_pane(text: str) -> str:
    """The left half at the workflow's 100-column dual layout."""
    return "\n".join(line[:50] for line in text.splitlines())


def right_pane(text: str) -> str:
    """The right half at the workflow's 100-column dual layout."""
    return "\n".join(line[50:] for line in text.splitlines())


def run(cmd: list[str], timeout: float = 30.0, input_text: str | None = None) -> subprocess.CompletedProcess:
    """`subprocess.run` with actionable failures (stdout/stderr on the exception)."""
    try:
        return subprocess.run(
            cmd, check=True, capture_output=True, text=True, timeout=timeout, input=input_text
        )
    except subprocess.CalledProcessError as error:
        raise AssertionError(
            f"command failed (exit {error.returncode}): {' '.join(cmd)}\n"
            f"--- stdout ---\n{error.stdout}\n--- stderr ---\n{error.stderr}"
        ) from error
    except subprocess.TimeoutExpired as error:
        raise AssertionError(f"command timed out after {timeout}s: {' '.join(cmd)}") from error


def resolve_binary(value: str | None) -> Path:
    if value:
        binary = Path(value).resolve()
    else:
        # Walk up to the workspace root instead of counting parents —
        # `openspec archive` moves this script one level deeper.
        repo_root = Path(__file__).resolve().parent
        while repo_root != repo_root.parent and not (repo_root / "Cargo.toml").is_file():
            repo_root = repo_root.parent
        if not (repo_root / "Cargo.toml").is_file():
            raise AssertionError("cannot locate the workspace root (no Cargo.toml above this script)")
        candidates = sorted((repo_root / "dist").glob("helm-tui-*-x86_64-linux-musl"))
        if not candidates:
            raise AssertionError(
                f"no packaged binary under {repo_root / 'dist'}; run "
                "openspec/changes/v2-c-release-gate/scripts/package-tui-static.sh first"
            )
        binary = candidates[-1]
    if not binary.is_file() or not os.access(binary, os.X_OK):
        raise AssertionError(f"helm-tui binary is not executable: {binary}")
    return binary


def require_tools() -> None:
    for tool in ("docker", "ssh", "ssh-keygen"):
        if shutil.which(tool) is None:
            raise AssertionError(f"required tool not found on PATH: {tool}")


def free_port_or_fail(port: int) -> None:
    with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as probe:
        probe.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
        try:
            probe.bind(("127.0.0.1", port))
        except OSError as error:
            raise AssertionError(
                f"port {port} is busy ({error}); set HELM_E2E_SSH_PORT to another high port"
            ) from error


class SshHost:
    """One throwaway Alpine sshd container plus an ephemeral client keypair.

    `with SshHost(binary) as host:` brings the container up (ephemeral host
    key, key-only auth for a dedicated non-root user, the packaged binary
    bind-mounted read-only) and tears it down (`docker rm -f` + temp key
    dir removal) on every exit path, including exceptions and signals.
    """

    def __init__(self, binary: Path) -> None:
        self.binary = binary
        self.port = int(os.environ.get("HELM_E2E_SSH_PORT", str(DEFAULT_PORT)))
        self.name = f"helm-tui-e2e-ssh-{uuid.uuid4().hex[:10]}"
        self.tmp = Path(tempfile.mkdtemp(prefix="helm-tui-e2e-ssh-"))
        self.key = self.tmp / "id_ed25519"
        self.user = CONTAINER_USER
        self.home = f"/home/{self.user}"
        self._container_started = False

    def __enter__(self) -> "SshHost":
        free_port_or_fail(self.port)
        self._build_image()
        self._generate_client_key()
        self._start_container()
        self._provision_sshd()
        self._wait_for_port()
        return self

    def __exit__(self, exc_type, exc, tb) -> bool:
        if self._container_started:
            subprocess.run(["docker", "rm", "-f", self.name], capture_output=True, text=True, timeout=30)
        shutil.rmtree(self.tmp, ignore_errors=True)
        return False

    def _build_image(self) -> None:
        # Cached after the first run (Docker layer cache), same trick as
        # package-tui-static.sh's throwaway builder image.
        dockerfile = "FROM alpine:3\nRUN apk add --no-cache openssh-server\n"
        run(["docker", "build", "-t", SSHD_IMAGE, "-"], timeout=180, input_text=dockerfile)

    def _generate_client_key(self) -> None:
        run(["ssh-keygen", "-t", "ed25519", "-N", "", "-f", str(self.key), "-q"], timeout=15)

    def _start_container(self) -> None:
        run(
            [
                "docker", "run", "-d", "--name", self.name,
                "-p", f"127.0.0.1:{self.port}:22",
                "-v", f"{self.binary}:/usr/local/bin/helm-tui:ro",
                SSHD_IMAGE, "sleep", "infinity",
            ],
            timeout=30,
        )
        self._container_started = True

    def exec_(self, *cmd: str, timeout: float = 20.0) -> subprocess.CompletedProcess:
        return run(["docker", "exec", self.name, *cmd], timeout=timeout)

    def _provision_sshd(self) -> None:
        # Host key generated fresh per container — never reused across runs.
        self.exec_("ssh-keygen", "-A")
        self.exec_(
            "sh", "-c",
            f"adduser -D -h {self.home} -s /bin/sh {self.user} && passwd -u {self.user}",
        )
        self.exec_("sh", "-c", f"mkdir -p {self.home}/.ssh && chmod 700 {self.home}/.ssh")
        run(
            ["docker", "cp", f"{self.key}.pub", f"{self.name}:{self.home}/.ssh/authorized_keys"],
            timeout=15,
        )
        self.exec_(
            "sh", "-c",
            f"chown -R {self.user}:{self.user} {self.home}/.ssh && "
            f"chmod 600 {self.home}/.ssh/authorized_keys && "
            "printf '\\nPasswordAuthentication no\\nPermitRootLogin no\\n"
            "KbdInteractiveAuthentication no\\n' >> /etc/ssh/sshd_config",
        )
        # Key-only auth for a dedicated non-root user; root login stays disabled.
        subprocess.run(
            ["docker", "exec", "-d", self.name, "sh", "-c", "/usr/sbin/sshd -D -e > /var/log/sshd.log 2>&1"],
            check=True, capture_output=True, text=True, timeout=15,
        )

    def _sshd_log(self) -> str:
        try:
            return self.exec_("sh", "-c", "cat /var/log/sshd.log 2>/dev/null || true").stdout
        except AssertionError as error:
            return f"(sshd log unavailable: {error})"

    def _wait_for_port(self, timeout: float = 15.0) -> None:
        deadline = time.monotonic() + timeout
        while time.monotonic() < deadline:
            try:
                with socket.create_connection(("127.0.0.1", self.port), timeout=1):
                    return
            except OSError:
                time.sleep(0.2)
        raise AssertionError(
            f"sshd on 127.0.0.1:{self.port} never accepted connections\n--- sshd log ---\n{self._sshd_log()}"
        )

    def ssh_argv(self, tty: bool, command: str | None = None) -> list[str]:
        argv = [
            "ssh",
            "-o", "StrictHostKeyChecking=no",
            "-o", "UserKnownHostsFile=/dev/null",
            "-o", "ConnectTimeout=5",
            "-i", str(self.key),
            "-p", str(self.port),
        ]
        if tty:
            argv.append("-tt")
        argv.append(f"{self.user}@127.0.0.1")
        if command is not None:
            argv.append(command)
        return argv

    def run_remote(self, command: str, timeout: float = 20.0) -> subprocess.CompletedProcess:
        """Non-interactive remote command; binary-safe (no PTY, no CRLF translation)."""
        return subprocess.run(
            self.ssh_argv(False, command), capture_output=True, timeout=timeout
        )


def build_fixture(host: SshHost, payload: bytes) -> None:
    """Distinctive-name-and-content fixture tree under the container user's home."""
    setup = (
        "set -e; "
        f'FIX="$HOME/{FIXTURE_DIRNAME}"; '
        'mkdir -p "$FIX/src-zone" "$FIX/dst-zone" "$HOME/state"; '
        "printf '%s' 'root marker ssh-e2e' > \"$FIX/root-marker-ssh-e2e.txt\"; "
        "printf '%s' 'match body' > \"$FIX/filter-hit-ssh.txt\"; "
        "printf '%s' 'miss body' > \"$FIX/filter-miss-ssh.log\"; "
        "printf 'VIEWER-BODY-4c8a-unique\\n' > \"$FIX/view-target-ssh.txt\"; "
        "printf '%s' 'findable' > \"$FIX/search-hit-zzzq7.txt\""
    )
    result = host.run_remote(setup)
    if result.returncode != 0:
        raise AssertionError(
            f"fixture setup failed (exit {result.returncode})\n"
            f"stdout: {result.stdout.decode(errors='replace')}\nstderr: {result.stderr.decode(errors='replace')}"
        )
    payload_b64 = base64.b64encode(payload).decode("ascii")
    write_payload = (
        f'printf %s "{payload_b64}" | base64 -d > "$HOME/{FIXTURE_DIRNAME}/src-zone/payload-ssh.bin"'
    )
    result = host.run_remote(write_payload)
    if result.returncode != 0:
        raise AssertionError(
            f"payload fixture write failed (exit {result.returncode})\n"
            f"stdout: {result.stdout.decode(errors='replace')}\nstderr: {result.stderr.decode(errors='replace')}"
        )


class SshTuiProcess:
    """Drives the packaged binary over a genuine `ssh -tt` PTY session."""

    def __init__(self, host: SshHost, fixture_root_remote: str) -> None:
        self.rows, self.cols = 28, 100
        master, slave = pty.openpty()
        self.master = master
        self._set_size(slave, self.rows, self.cols)
        remote_cmd = (
            f'HELM_QUEUE_DIR="$HOME/state/queue" '
            f'HELM_SETTINGS_FILE="$HOME/state/settings.toml" '
            f'TERM=xterm-256color exec /usr/local/bin/helm-tui "{fixture_root_remote}"'
        )
        env = os.environ.copy()
        env["TERM"] = "xterm-256color"
        argv = host.ssh_argv(True, remote_cmd)
        self.proc = subprocess.Popen(
            argv,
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
        fcntl.ioctl(fd, termios.TIOCSWINSZ, struct.pack("HHHH", rows, cols, 0, 0))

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

    def wait_screen(self, description: str, predicate, timeout: float = 15.0) -> str:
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
        deadline = time.monotonic() + 5.0
        while time.monotonic() < deadline and self.proc.poll() is None:
            self.drain()
        if self.proc.poll() != 0:
            self.fail(f"quit returned {self.proc.poll()}")

    def cleanup_after_failure(self) -> None:
        if self.proc.poll() is None:
            os.killpg(self.proc.pid, signal.SIGTERM)
            try:
                self.proc.wait(timeout=3)
            except subprocess.TimeoutExpired:
                os.killpg(self.proc.pid, signal.SIGKILL)
                self.proc.wait(timeout=3)

    def close_fd(self) -> None:
        os.close(self.master)

    def settle(self, duration: float = 0.3) -> None:
        """Give the remote event loop time to consume a keystroke with no
        text-visible effect of its own (e.g. a cursor move within a
        single-row filtered list) before the next keystroke is sent."""
        deadline = time.monotonic() + duration
        while time.monotonic() < deadline:
            self.drain(timeout=0.05)


def probe(binary: Path) -> None:
    """Real container + ssh + binary smoke check — not an `echo`."""
    with SshHost(binary) as host:
        build_fixture(host, payload=b"probe-payload\n")

        trivial = host.run_remote("echo PROBE_REMOTE_OK && id -un")
        trivial_out = trivial.stdout.decode(errors="replace")
        if trivial.returncode != 0 or "PROBE_REMOTE_OK" not in trivial_out:
            raise AssertionError(
                f"trivial remote command failed (exit {trivial.returncode})\n"
                f"stdout: {trivial_out}\nstderr: {trivial.stderr.decode(errors='replace')}"
            )
        if CONTAINER_USER not in trivial_out:
            raise AssertionError(f"remote command did not run as {CONTAINER_USER}: {trivial_out!r}")

        tui = SshTuiProcess(host, f"$HOME/{FIXTURE_DIRNAME}")
        succeeded = False
        try:
            # Proves the static binary really executes on the glibc-free
            # host: it opened a session and rendered fixture-specific
            # content, not merely "command not found" / a dynamic-linker
            # failure.
            tui.wait_screen(
                "real-directory render on the glibc-free host",
                lambda s: "root-marker-ssh-e2e.txt" in s,
            )
            tui.quit_cleanly()
            succeeded = True
        finally:
            if not succeeded:
                tui.cleanup_after_failure()
            tui.close_fd()
    print(PROBE_OK)


def full(binary: Path) -> None:
    payload = f"helm-tui-ssh-e2e-payload\x00{uuid.uuid4().hex}\n".encode()
    with SshHost(binary) as host:
        build_fixture(host, payload)
        fixture_root = f"$HOME/{FIXTURE_DIRNAME}"
        tui = SshTuiProcess(host, fixture_root)
        succeeded = False
        try:
            tui.wait_screen(
                "startup dual-pane fixture render",
                lambda s: "[L active]" in s
                and "[R]" in s
                and "root-marker-ssh-e2e.txt" in s
                and "search-hit-zzzq7.txt" in s,
            )

            # Pane navigation: directories sort first (dst-zone, src-zone);
            # Home selects the first row.
            tui.send(b"\x1b[H\r")
            tui.wait_screen("left pane inside dst-zone", lambda s: "/dst-zone" in left_pane(s))
            tui.send(b"\t")
            tui.wait_screen("right pane active", lambda s: "[R active]" in s)

            # Ctrl+F quick filter, still at fixture root on the right pane.
            tui.send(b"\x06")
            tui.wait_screen("Ctrl+F editor", lambda s: "Filter [editing]" in s)
            tui.send(b"filter-hit-ssh")
            tui.wait_screen(
                "live filtered subset",
                lambda s: "filter-hit-ssh.txt" in right_pane(s)
                and "filter-miss-ssh.log" not in right_pane(s)
                and "1 matches" in s,
            )
            tui.send(b"\x1b")
            tui.wait_screen(
                "cleared filter", lambda s: "filter-miss-ssh.log" in s and "Filter: off" in s
            )

            # Continue pane navigation: right -> src-zone (second directory).
            tui.send(b"\x1b[H\x1b[B\r")
            tui.wait_screen(
                "right pane inside src-zone",
                lambda s: "/src-zone" in s and "payload-ssh.bin" in s,
            )

            # Selection + F5 copy into the (empty) destination — no conflict.
            tui.send_and_wait_for_output(b"\x1b[2~", "Insert selected the payload source")
            tui.send(b"\x1b[15~")

            tui.send(b"\x1bOQ")  # F2: full jobs panel
            tui.wait_screen(
                "F2 jobs panel shows the completed copy",
                lambda s: "Jobs" in s and "#job 1 copy [DONE]" in s,
            )
            tui.send(b"\x1b")  # Esc back to Normal
            tui.wait_screen("back to Normal shell", lambda s: "[R active]" in s or "[L active]" in s)

            # F3 view: back to fixture root, isolate the viewer target, open it.
            tui.send(b"\x7f")  # Backspace: src-zone -> fixture root
            tui.wait_screen("right pane back at fixture root", lambda s: "view-target-ssh.txt" in s)
            tui.send(b"\x06")
            tui.wait_screen("Ctrl+F editor for the viewer target", lambda s: "Filter [editing]" in s)
            tui.send(b"view-target-ssh")
            tui.wait_screen(
                "filtered to the single viewer target",
                lambda s: "view-target-ssh.txt" in right_pane(s) and "1 matches" in s,
            )
            tui.send(b"\r")  # commit filter, back to Normal
            tui.settle()
            # Backspace up from src-zone conventionally leaves the cursor on
            # the src-zone row; force it onto the filtered subset's sole row
            # before F3 so the viewer opens the fixture file, not a stale
            # directory selection.
            tui.send(b"\x1b[H")
            tui.settle()
            tui.send(b"\x1bOR")  # F3
            tui.wait_screen(
                "viewer renders fixture content",
                lambda s: "Viewer" in s and "VIEWER-BODY-4c8a-unique" in s,
            )
            tui.send(b"\x1b")  # Esc closes the viewer
            tui.wait_screen("viewer closed", lambda s: "Viewer" not in s)
            tui.send(b"\x06")
            tui.wait_screen("Ctrl+F editor to clear the residual filter", lambda s: "Filter [editing]" in s)
            tui.send(b"\x1b")
            tui.wait_screen("filter cleared before search", lambda s: "Filter: off" in s)

            # Alt+F7 search.
            tui.send(b"\x1b[18;3~")
            tui.wait_screen("search form opened", lambda s: "Name:" in s and "Results" in s)
            tui.send(b"search-hit-zzzq7")
            tui.send(b"\r")
            tui.wait_screen(
                "search finds the fixture-specific hit",
                lambda s: "search-hit-zzzq7.txt" in s and "Complete" in s,
            )
            tui.send(b"\x1b[18;3~")  # Alt+F7 again hides the search panel
            tui.wait_screen("back to Normal shell after search", lambda s: "Name:" not in s)

            tui.quit_cleanly()
            succeeded = True
        finally:
            if not succeeded:
                tui.cleanup_after_failure()
            tui.close_fd()

        # After the session: read the copy destination back over ssh and
        # assert exact bytes (binary-safe, no PTY on this channel).
        readback = host.run_remote(f'cat "$HOME/{FIXTURE_DIRNAME}/dst-zone/payload-ssh.bin"', timeout=15)
        if readback.returncode != 0:
            raise AssertionError(
                f"copy destination readback failed (exit {readback.returncode})\n"
                f"stderr: {readback.stderr.decode(errors='replace')}"
            )
        if readback.stdout != payload:
            raise AssertionError(
                "copy destination bytes do not match the source payload exactly\n"
                f"expected ({len(payload)} bytes): {payload!r}\n"
                f"actual ({len(readback.stdout)} bytes): {readback.stdout!r}"
            )
    print(FULL_OK)


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--probe", action="store_true")
    parser.add_argument("binary", nargs="?", default=None)
    args = parser.parse_args()
    require_tools()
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
