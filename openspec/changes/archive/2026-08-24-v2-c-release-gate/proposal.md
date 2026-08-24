# v2-c-release-gate

## Why

V2-c ("helm-tui v1") is functionally complete but cannot be declared done:
its two release gates from `docs/V2-PLAN.md` — single static binary packaging
and a real plain-SSH acceptance run — are still open. Closing them unblocks
the V2 release cut.

## What Changes

- Package `helm-tui` as a single static Linux binary
  (`x86_64-unknown-linux-musl`) via a repeatable script that builds in a
  `rust:alpine` container (host needs only Docker; aws-lc-sys gets cmake/go
  inside the container), emits `dist/` artifacts with checksums, and verifies
  the result is statically linked.
- Add a real plain-SSH acceptance loop: a throwaway containerized sshd
  (ephemeral host keys, key-only auth, high port) runs the packaged static
  binary; the host drives a genuine `ssh -tt` PTY session through the daily
  workflow (navigate, Ctrl+F filter, select, F5 copy, F3 view, Alt+F7 search,
  clean exit) with fixture-specific assertions. Alpine's lack of glibc makes
  a passing run double as proof of static linking.
- Extend `.github/workflows/release.yml` with a `tui-static` job producing
  the same musl artifact on tag/dispatch (CI trigger policy unchanged).
- Update `docs/running-helm.md` and `docs/V2-PLAN.md` to record the closed
  gates.

## Capabilities

### New Capabilities

_None._

### Modified Capabilities

- `helm-tui`: add requirements for single-static-binary packaging and for a
  plain-SSH acceptance loop against the packaged binary.
- `release-workflow`: the release workflow additionally builds and attaches
  the static `helm-tui` Linux artifact.

## Impact

- New scripts under this change's `scripts/` (packaging + ssh acceptance);
  no production Rust code changes expected.
- `.github/workflows/release.yml` gains one job.
- Docs: `docs/running-helm.md`, `docs/V2-PLAN.md`.
- No dependency changes (russh/aws-lc backend kept as pinned).
- Requires Docker on the machine running the packaging/acceptance scripts.

## Decision record

Brainstorm decisions: `.forge/sessions/20260824T150403Z-v2-c-release-gate-7863a0/brainstorm/decisions.md`.

This change is recorded as ADR-0081
(`docs/adr/0081-static-musl-packaging-and-ssh-acceptance-gate-tui-releases.md`).
