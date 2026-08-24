## ADDED Requirements

### Requirement: Release workflow attaches a static helm-tui Linux artifact

`.github/workflows/release.yml` SHALL include a job that builds `helm-tui`
for `x86_64-unknown-linux-musl` on the same tag and manual-dispatch triggers
as the installer jobs, SHALL verify the result is statically linked before
publishing, and SHALL attach the binary and its SHA-256 checksum to the draft
Release (tag runs) or upload them as workflow artifacts (dispatch runs).

#### Scenario: Tag run attaches the static TUI binary

- **WHEN** a `v*.*.*` tag triggers the release workflow
- **THEN** the draft Release includes `helm-tui-<tag>-x86_64-linux-musl` and
  its `.sha256`, produced by a job whose static-linkage check passed

#### Scenario: Dispatch run uploads artifacts only

- **WHEN** the workflow runs via manual dispatch
- **THEN** the static TUI binary and checksum appear as workflow artifacts
  and no GitHub Release is created
