## 1. Static packaging

- [x] 1.1 Write `scripts/package-tui-static.sh` (under this change): Docker
  `rust:alpine` build of `helm-tui` for `x86_64-unknown-linux-musl`, emitting
  `dist/helm-tui-<version>-x86_64-linux-musl` + `.sha256`, with a failing
  static-linkage check for dynamic outputs
- [x] 1.2 Run the script locally; confirm the artifact builds, the
  static-linkage check passes, and the binary prints a usable failure on a
  TTY-less invocation (sanity execution)

## 2. Plain-SSH acceptance

- [x] 2.1 Write `scripts/e2e-tui-ssh.sh` (under this change): throwaway
  Alpine sshd container (ephemeral host key, generated client key, high
  port), packaged binary + fixture tree mounted in; PTY driver runs the
  daily workflow over `ssh -tt` with fixture-specific assertions (rendered
  filter/search/viewer content, exact copied destination bytes read back
  over ssh, clean exit)
- [x] 2.2 Run the acceptance loop against the task-1 artifact until green;
  record the transcript/summary in the change directory

## 3. CI + docs

- [x] 3.1 Add the `tui-static` job to `.github/workflows/release.yml`
  (musl target + static check + artifact/Release upload per the
  release-workflow delta)
- [x] 3.2 Update `docs/running-helm.md` (static packaging + ssh acceptance
  now exist; how to run them) and `docs/V2-PLAN.md` (V2-c gates closed,
  V2-c exit satisfied)
