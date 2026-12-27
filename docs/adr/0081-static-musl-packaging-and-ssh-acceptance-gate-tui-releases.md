# 0081. Static musl packaging and a real-SSH acceptance loop gate TUI releases

- **Status**: Superseded by ADR-0221
- **Date**: 2026-08-24
- **Area**: release / helm-tui
- **Related**: openspec/changes/archive/2026-08-24-v2-c-release-gate/, ADR-0004 (remote core over ssh), docs/V2-PLAN.md V2-c

## Context

V2-c promised helm-tui as a single static binary ("scp it to the NAS") plus a
final acceptance pass over plain ssh, and both gates stayed open after the
feature work shipped. The SFTP stack (russh) pulls aws-lc-sys, a C crypto
library that needs cmake/cc/go at build time, and dev hosts cannot be assumed
to carry a musl toolchain.

## Decision

`helm-tui` releases as a statically linked `x86_64-unknown-linux-musl`
binary, built **inside a `rust:alpine` Docker container** (Alpine's Rust is
musl-native, so no cross-compilation) by a repeatable script that emits a
checksummed `dist/` artifact and refuses anything that is not a static
x86-64 ELF. The release gate is a **plain-SSH acceptance loop**: a throwaway
glibc-free Alpine sshd container (ephemeral keys, key-only auth) runs the
packaged binary while a PTY driver on the host drives the full daily
workflow over a genuine `ssh -tt` session with fixture-content and
byte-exact copy assertions. Because the host is glibc-free, a wrongly built
dynamic binary cannot even start — the acceptance run doubles as proof of
static packaging. `release.yml` reproduces the build (`tui-static` job,
musl-tools cross path with explicit musl CC/linker env) and attaches the
artifact to tagged releases.

## Alternatives considered

- **Host musl toolchain** (musl-tools + cmake on each dev machine) —
  rejected: per-machine setup, sudo required, fragile.
- **Switching russh's crypto backend to `ring`** to ease static builds —
  rejected: changes a pinned production dependency to solve a packaging
  problem.
- **glibc + `crt-static`** — rejected: glibc static binaries are not truly
  portable (NSS dlopen).
- **Simulated ssh (local PTY only)** for the final gate — rejected: the V2-c
  exit line is "full daily workflow over plain ssh"; only a real ssh channel
  proves it.

## Consequences

### Positive
- Any machine with Docker can produce and verify the release artifact.
- The gate cannot be faked: assertions key on per-run unique bytes (uuid +
  embedded NUL) read back over a second ssh channel.
- The musl build surfaced and fixed a real portability bug (FICLONE ioctl
  constant typed for glibc only).

### Negative
- The CI job cross-compiles (ubuntu + musl-tools) rather than the proven
  alpine-native path; first real signal arrives on a tag/dispatch run — do a
  `workflow_dispatch` dry run before relying on it for a release.
- `needs: release` couples the artifact to all three installer legs (filed
  as finding F90).

### Neutral
- The acceptance loop drives around an open helm-core defect (cursor acts on
  a filter-hidden row, finding F89) with one extra keystroke; fixing it is
  product work, not release work.

## References

- Archive: openspec/changes/archive/2026-08-24-v2-c-release-gate/
- Scripts: `scripts/package-tui-static.sh`, `scripts/e2e-tui-ssh.sh` (inside
  the archive; both locate the workspace root dynamically, so they run from
  the archived location)
- CI: `.github/workflows/release.yml` `tui-static` job
- Promoted specs: openspec/specs/helm-tui/spec.md,
  openspec/specs/release-workflow/spec.md
