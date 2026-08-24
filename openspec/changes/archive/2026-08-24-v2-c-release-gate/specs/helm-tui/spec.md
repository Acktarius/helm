## ADDED Requirements

### Requirement: Single static Linux binary packaging

The project SHALL provide a repeatable packaging script that builds `helm-tui`
as a statically linked `x86_64-unknown-linux-musl` release binary and writes
it, with a SHA-256 checksum, to a `dist/` output directory. The script SHALL
verify static linkage (dynamic-executable probes such as `ldd` report no
dynamic interpreter) and SHALL fail when the artifact is dynamically linked.
The build SHALL run inside a container so a host with only Docker can produce
the artifact without installing a musl toolchain.

#### Scenario: Packaging produces a verified static artifact

- **WHEN** the packaging script runs on a host with Docker and no musl
  toolchain
- **THEN** it emits `dist/helm-tui-<version>-x86_64-linux-musl` plus a
  `.sha256` file, and its static-linkage check passes

#### Scenario: Dynamic output fails the gate

- **WHEN** the produced binary requires a dynamic interpreter
- **THEN** the script exits non-zero and names the failed static check

### Requirement: Plain-SSH acceptance loop for the packaged binary

The change SHALL include an executable acceptance loop that runs the packaged
static `helm-tui` binary on a glibc-free sshd host (containerized, ephemeral
keys, key-only auth) and drives it from the local machine through a genuine
`ssh` PTY session. The loop SHALL cover the daily workflow — startup render,
pane navigation, Ctrl+F quick filter, selection, F5 copy, F3 view, Alt+F7
search, and clean exit — through production input and dispatch paths, and
SHALL assert fixture-specific rendered content and exact copied destination
bytes so static labels and no-op handlers cannot pass.

#### Scenario: Daily workflow passes over real ssh

- **WHEN** the acceptance loop runs against the packaged binary on the
  glibc-free ssh host
- **THEN** every workflow step asserts fixture-specific evidence (rendered
  hits, viewer content, copied bytes read back over ssh) and the session
  exits cleanly

#### Scenario: Packaging reality is enforced by the runtime

- **WHEN** the binary under test is dynamically linked against glibc
- **THEN** it cannot start on the glibc-free ssh host and the loop fails
