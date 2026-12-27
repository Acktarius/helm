# 0221. No separate static Linux download of helm-tui

- **Status**: Accepted
- **Date**: 2026-12-27
- **Area**: release / helm-tui
- **Related**: supersedes ADR-0081

## Context

ADR-0081 promised `helm-tui` as one static musl file. `helm-platform` has since
come to depend on `gio` and `glib` on Linux, for the clipboard, file icons,
default apps and network shares. Those libraries cannot be linked statically
here, so the `tui-static` job failed and every release run would have ended red.

## Decision

Drop the static download, its CI job and its spec requirements. `helm-tui` ships
in the Windows and Debian installers.

## Alternatives considered

- **Leave `gio`/`glib` out of musl builds**: rejected for now. It needs a second
  Linux path for each of those features, for a download nobody has asked for.

## Consequences

- A release run finishes once the three installer builds do.
- `helm-tui` cannot be copied as one file to a machine without glibc, such as
  some NAS systems.
- The old scripts stay in the archived change
  `openspec/changes/archive/2026-08-24-v2-c-release-gate/`. They no longer build.
