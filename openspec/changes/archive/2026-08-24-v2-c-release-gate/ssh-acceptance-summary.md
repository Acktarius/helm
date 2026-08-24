# v2-c-release-gate — plain-SSH acceptance run summary

Task 2.2: the acceptance loop (`scripts/e2e-tui-ssh.sh`) run against the
group-1 artifact until green.

## Artifact under test

`dist/helm-tui-0.1.0-x86_64-linux-musl` (produced by
`scripts/package-tui-static.sh`; static-linkage check passed there).

## Command + result

```
$ bash openspec/changes/v2-c-release-gate/scripts/e2e-tui-ssh.sh
TUI_SSH_E2E_OK
$ echo $?
0
```

Also exercised in probe mode (`--probe`): brings the container up, runs a
trivial non-interactive remote command, launches the packaged binary far
enough to render fixture-specific content over ssh, tears down — prints
`TUI_SSH_PROBE_OK`, exit 0.

Both runs leave no containers or temp key directories behind (`docker ps -a`
and `/tmp` checked clean after each run); the cached `helm-tui-e2e-sshd:alpine`
helper image (openssh-server pre-installed, ~10.7 MB) is intentionally kept
between runs for speed, the same pattern `package-tui-static.sh` uses for its
builder image.

## Host topology

- One throwaway Alpine 3 container (`alpine:3`, no glibc), openssh-server
  installed from a small cached builder image.
- Host key generated fresh per container (`ssh-keygen -A`), never reused.
- A dedicated non-root user (`tester`); root login disabled
  (`PermitRootLogin no`). Key-only auth: a fresh ed25519 client keypair is
  generated per run in a private temp dir, the public half becomes
  `authorized_keys`, `PasswordAuthentication no` and
  `KbdInteractiveAuthentication no` are set. The user's real `~/.ssh` is
  never touched.
- sshd published on `127.0.0.1:22422` (override via `HELM_E2E_SSH_PORT`); the
  port is probed for availability before container start and the script
  fails with a clear message if it's busy.
- The packaged binary is bind-mounted read-only into the container at
  `/usr/local/bin/helm-tui`.
- Cleanup (`docker rm -f` + temp key dir removal) runs on every exit path,
  including exceptions, via a `with`-managed `SshHost`.

## Workflow steps the green run executed (in order)

1. **Startup render** — `ssh -tt` PTY session launches the packaged binary
   against a generated fixture tree; asserts the dual-pane shell renders
   fixture-specific names (`root-marker-ssh-e2e.txt`,
   `search-hit-zzzq7.txt`).
2. **Pane navigation** — left pane enters `dst-zone` (directories sort
   first), `Tab` switches the right pane active.
3. **Ctrl+F quick filter** — filters the right pane (still at the fixture
   root) to `filter-hit-ssh`; asserts the live subset shows only
   `filter-hit-ssh.txt` (`filter-miss-ssh.log` absent, `1 matches`), then
   clears the filter and asserts `filter-miss-ssh.log` reappears with
   `Filter: off`.
4. **Continued navigation + selection** — right pane enters `src-zone`;
   `Insert` selects `payload-ssh.bin`.
5. **F5 copy** — copies the selection into the empty `dst-zone`; `F2` opens
   the full jobs panel and asserts `#job 1 copy [DONE]`.
6. **F3 view** — back at the fixture root, filters to the sole
   `view-target-ssh.txt`, opens the viewer with `F3`, and asserts the
   rendered content contains `VIEWER-BODY-4c8a-unique`; closes with `Esc`.
7. **Alt+F7 search** — opens the find-files form, types
   `search-hit-zzzq7`, presses `Enter`, and asserts the results list shows
   `search-hit-zzzq7.txt` with a `Complete` status; `Alt+F7` again hides the
   panel.
8. **Clean exit** — sends `q`; asserts the remote `ssh` process exits `0`.
9. **Post-session readback** — a fresh non-interactive `ssh … cat` reads
   `dst-zone/payload-ssh.bin` back and asserts the bytes are byte-exact to
   the source payload (including its embedded NUL byte), not merely
   same-length or same-hash-by-luck.

## Fixture-specific strings asserted (examples)

- `VIEWER-BODY-4c8a-unique` — F3 viewer content assertion; a static label or
  no-op handler cannot produce this string.
- `helm-tui-ssh-e2e-payload\x00<per-run uuid4 hex>\n` — the F5 copy payload;
  the post-session `ssh … cat` readback must return these exact bytes
  (embedded NUL included) for the run to pass.

## Packaging-reality scenario

Not exercised as a separate negative-path branch: the acceptance host is
genuinely glibc-free (Alpine, no compat layer), so a dynamically linked
`helm-tui` cannot exec there at all — the very first `wait_screen` (startup
render) would time out with no rendered output. The static artifact under
test passed, which is the positive proof this scenario requires; the
negative case is enforced by the host's actual absence of glibc, not
simulated.
