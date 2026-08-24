# release-workflow Specification

## Purpose
TBD - created by archiving change phase-7-packaging. Update Purpose after archive.
## Requirements
### Requirement: Tag-driven draft GitHub Release with installers
The repository SHALL provide `.github/workflows/release.yml` that runs on pushes
of version tags matching `v*.*.*`, builds `helm-desktop` installers on Linux,
Windows, and macOS, and attaches the resulting artifacts to a **draft** GitHub
Release for that tag.

#### Scenario: Version tag creates a draft Release with artifacts
- **WHEN** a `v*.*.*` tag is pushed and the release workflow completes
  successfully
- **THEN** a draft GitHub Release exists for that tag and includes installer
  artifacts from each matrix OS job

### Requirement: Manual dry-run without a Release
The release workflow SHALL support `workflow_dispatch` such that a manual run
builds installers and uploads them as workflow artifacts without requiring a
git tag and without creating a GitHub Release.

#### Scenario: Dispatch dry-run uploads workflow artifacts
- **WHEN** the release workflow is manually dispatched
- **THEN** it builds installers and uploads them as GitHub Actions artifacts,
  and it does not create a GitHub Release solely because of the dispatch

### Requirement: Optional signing secrets skip cleanly
The release workflow SHALL accept optional platform signing / notarization
secrets. When those secrets are absent, the build SHALL still succeed and
produce unsigned (or platform-default unsigned) installers. Documentation
(`docs/packaging.md` and/or the Release body template) SHALL state that builds
are unsigned until secrets are configured.

#### Scenario: Missing signing secrets do not fail the job
- **WHEN** the release workflow runs without signing secrets configured
- **THEN** the job completes successfully with installer artifacts and does
  not treat missing signing material as a hard failure

### Requirement: Release notes remind soak prerequisite
The draft Release body (or workflow-generated notes) SHALL remind operators
that a release tag is expected only after green full-profile soak evidence on
reference hardware per `docs/soak.md`, and SHALL NOT claim that the packaging
workflow itself executed or verified that soak run.

#### Scenario: Release body references soak docs
- **WHEN** a draft Release is created by the tag-triggered workflow
- **THEN** its body references the soak release rule / `docs/soak.md` without
  asserting that Actions ran full-profile soak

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

