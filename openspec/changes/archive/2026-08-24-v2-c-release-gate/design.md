# v2-c-release-gate — design

## Context

`helm-tui` builds and passes its committed PTY product loops as a glibc
binary, but V2-c's plan line requires a single static binary ("scp it to the
NAS") and a final acceptance pass over real ssh. The host development machine
has Docker but no musl toolchain, no cmake/clang, and no sshd. The SFTP stack
(russh 0.60.2) pulls `aws-lc-sys`, a C crypto library that needs cmake, a C
compiler, and go at build time.

## Goals / Non-Goals

**Goals:**

- Repeatable, host-independent production of a statically linked
  `helm-tui` binary for `x86_64-unknown-linux-musl`, with checksums.
- An executable plain-SSH acceptance loop that drives the packaged binary
  over a genuine `ssh` PTY through the daily workflow with
  fixture-specific assertions.
- The same artifact produced by `release.yml` on tag/dispatch.

**Non-Goals:**

- R9 real-GPU verification (hardware unavailable; explicitly skipped by user).
- Non-Linux static targets; desktop packaging changes.
- Changing the russh crypto backend. Production Rust changes are limited to
  portability fixes the musl target itself forces (discovered during
  implementation: `helm-vfs`'s `FICLONE` ioctl constant is typed `c_ulong`,
  but musl's `libc::ioctl` request parameter is `c_int` — a one-line type
  fix, no behavior change).
- Publishing a GitHub release or pushing tags (separate, user-gated step).

## Decisions

- **Build in `rust:alpine` via Docker** (`docker run … rust:alpine`, with
  `apk add build-base cmake perl go musl-dev`): Alpine's Rust is musl-native,
  so `cargo build --release -p helm-tui` there yields a static binary without
  cross-compilation. Rejected: host musl toolchain (needs sudo apt + still
  lacks cmake); `cross` (extra tool, same Docker requirement).
- **Verification of "static"**: `ldd` on the artifact must report "not a
  dynamic executable" (or `file` shows "static-pie/statically linked"), and
  the acceptance run executes it on Alpine (no glibc present) — a dynamic
  binary cannot pass.
- **Acceptance topology**: one container runs Alpine + openssh-server with an
  ephemeral host key, a generated client keypair, root login restricted to
  key-only, and the packaged binary plus a fixture tree baked in via a bind
  mount. The host runs `ssh -tt -p <highport> -o StrictHostKeyChecking=no
  user@127.0.0.1 helm-tui` inside a PTY driven by the same
  dependency-free Python/pty pattern the committed V2-c loops use, so
  keystrokes and screen scraping go through a real ssh channel
  (`TERM=xterm-256color`).
- **Workflow coverage** (daily-workflow exit line): startup render, pane
  navigation into the fixture tree, Ctrl+F quick filter with a
  fixture-specific hit, selection, F5 copy confirmed by reading exact
  destination bytes over ssh afterwards, F3 viewer on a fixture file with
  content assertion, Alt+F7 search with a fixture-specific result, and clean
  exit leaving the terminal usable. Assertions target fixture content so
  static labels or no-op handlers cannot pass.
- **CI job**: `tui-static` in `release.yml` runs on ubuntu-latest with
  `rustup target add x86_64-unknown-linux-musl` + `musl-tools cmake` (runners
  have go), builds, asserts `ldd` static, uploads
  `helm-tui-<tag>-x86_64-linux-musl` + `sha256`. Docker-in-CI is avoided to
  keep the job cheap; the local script remains the canonical repro.

## Risks / Trade-offs

- **aws-lc-sys under musl** is the main build risk; both alpine (native) and
  ubuntu musl-tools (cross) paths are exercised, and failures surface at
  build time, not runtime.
- CI job compiles the workspace a fourth time on tags — acceptable; it is
  tag/dispatch-only.
- sshd container uses password-less key auth on localhost only; no secrets
  are persisted (ephemeral keys in a temp dir).
- The GNU-libc PTY loops remain the broad behavioral gate; the ssh loop
  focuses on transport + packaging reality, not exhaustive feature coverage.
