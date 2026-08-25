# 0083. F4 editor resolution uses platform fallbacks

- **Status**: Accepted
- **Date**: 2026-08-25
- **Area**: helm-platform / helm-core / helm-cli / desktop settings
- **Related**: openspec/changes/archive/2026-08-25-f4-platform-editor/,
  ADR-0044

## Context

ADR-0044 made F4 launch an external editor through a platform port, but a
fresh install still failed unless `VISUAL` or `EDITOR` was configured. Helm
needs a useful default on supported desktop platforms while preserving the
explicit user override and keeping macOS's `open -e` arguments out of a shell.

## Decision

Resolve the F4 editor in this order: attached `tools.editor`, non-empty
`VISUAL`, non-empty `EDITOR`, then the supported-platform default. The defaults
are `notepad.exe` on Windows, `open -e` on macOS, and `xdg-open` on Linux.
Represent the result as an executable plus fixed arguments, invoke it directly
without a shell, and append the target file last. If the selected executable
cannot start, report that error rather than silently trying a lower-priority
choice. Platforms without a default keep the typed not-configured error.

One-shot `helm-cli edit` has no settings store, so its usable precedence starts
at `VISUAL`; its error guidance must not claim that `tools.editor` is available.

This supersedes ADR-0044's environment-only editor-resolution rule. Its
platform port, local-path gate, detached launch, and F4 command decisions remain
in force.

## Alternatives considered

- **Keep environment-only resolution** — rejected because F4 would still fail
  on an untouched install.
- **Use only the OS default file handler** — rejected because it would ignore
  explicit Helm and environment editor choices.
- **Pass configured values through a shell** — rejected because it adds shell
  parsing and injection risk to a path that only needs an executable plus known
  fixed arguments.
- **Retry lower-priority choices after spawn failure** — rejected because it
  would hide a broken explicit configuration.

## Consequences

### Positive

- F4 works without setup on Windows, macOS, and Linux desktops.
- Existing Helm and machine-wide editor preferences keep their precedence.
- Platform commands remain typed, testable, and shell-free.

### Negative

- Linux uses the desktop file association, which may open a viewer; users who
  need a specific editor must set `tools.editor`, `VISUAL`, or `EDITOR`.
- Configured editor strings remain executable names only; embedded arguments
  are not parsed.

### Neutral

- The settings schema stays at version 1 because an empty editor value still
  means automatic resolution.
- Remote and archive paths remain outside the external-editor capability.

## References

- Archive: openspec/changes/archive/2026-08-25-f4-platform-editor/
- Promoted specs: openspec/specs/external-editor/spec.md,
  openspec/specs/settings-store/spec.md,
  openspec/specs/desktop-config-ui/spec.md,
  openspec/specs/helm-cli-ls/spec.md
