# 0161. Own command runs in the workspace

- **Status**: Accepted
- **Date**: 2026-12-03
- **Area**: Workspace, platform shell runner, CLI, desktop and TUI
- **Related**: [Command Dock change](../../openspec/changes/archive/2026-12-03-command-dock/proposal.md)

## Context

A command entered in either pane can change folders, create files, produce more output than a window can display, or start a child that outlives its shell. All three clients need to agree on which folder the command uses and what Stop does. The CLI must also be able to pipe the complete stdout and stderr into another program.

## Decision

The workspace owns classification, confirmation, history and the lifetime of a captured run. It records the originating tab and folder at submission. Pane navigation goes through the VFS. Shell execution requires a local working directory and goes through the platform shell runner. Frontends own drafts, focus and presentation.

The workspace reads both output streams asynchronously and keeps up to five runs. Each display buffer retains at most 1,000 lines and 64 KiB. Desktop and TUI receive a run identifier and generation, then query the output they need. The CLI can subscribe to the original bytes with backpressure and preserve each stream and the shell's exit code.

Explicit Stop targets the process tree through a Windows Job Object or POSIX process group. Normal shell exit allows a detached application to keep running. Commands requiring keyboard input use a separate terminal handoff or the TUI's attached console.

## Alternatives considered

- Launching a shell separately in each frontend would duplicate folder resolution, history and process-tree handling.
- Keeping the full transcript in the workspace would allow a verbose command to exhaust memory. Replaying a bounded transcript to CLI consumers would lose bytes.
- Running every line in an external terminal would make routine commands interrupt pane work and would give Helm no captured result to display.

## Consequences

### Positive

A shell command has the same submission rules across clients. A long build can produce a complete CLI log while the desktop keeps a bounded tail. Completion can refresh the pane where the command started even after focus moves.

### Negative

Earlier display lines can be evicted. A sixth concurrent capture must wait for one of the five running commands to finish. Shell file changes occur outside Helm Undo.

### Neutral

Interactive programs use the terminal's own input and screen. The dock uses its captured output view for noninteractive work.

## References

[Command Dock specification](../../openspec/specs/command-dock/spec.md) · [Workspace run lifecycle](../../crates/helm-core/src/workspace/cmdline/workspace.rs) · [Platform shell runner](../../crates/helm-platform/src/shell.rs)
