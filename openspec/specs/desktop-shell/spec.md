# desktop-shell Specification

## Purpose
TBD - created by archiving change phase-2b-i-desktop-shell. Update Purpose after archive.
## Requirements
### Requirement: The shell owns core state; the frontend renders it
The desktop shell SHALL hold exactly one `helm_core::Workspace` in process state and reach it only through `helm-api`'s command and query entry points. The rendering layer MUST NOT hold a second copy of any state core owns — cursor position, selection, sort, filter, tab set, or history.

Two sources of truth for a selection is not a display bug once the operation engine lands; it is a delete aimed at the wrong file. The frontend keeps only what a renderer must: scroll offset, viewport geometry, and the last window it was given.

#### Scenario: Navigation state survives a frontend reload
- **WHEN** the rendering layer is reloaded without restarting the shell process
- **THEN** the panes, tabs, cursor and selection it renders come back from core unchanged, because the frontend never held them

#### Scenario: The frontend cannot mutate state except through a command
- **WHEN** the exposed IPC surface is inspected
- **THEN** every state change goes through `handle_command`, and no entry point mutates workspace state directly

### Requirement: The shell starts, or says why
The shell SHALL open a window and render its first frame on every supported platform, and SHALL apply the WebKitGTK workaround the R9 spike identified rather than leaving it to the user.

On Linux, WebKitGTK was observed to render **nothing at all** — process alive, window never mapped, no error emitted — until `WEBKIT_DISABLE_DMABUF_RENDERER=1` was set. A toolkit that silently renders nothing reads to a user as "Helm does not start", and the failure produces no message to search for.

#### Scenario: The DMABUF workaround is applied by default on Linux
- **WHEN** the shell starts on Linux and the environment does not already set `WEBKIT_DISABLE_DMABUF_RENDERER`
- **THEN** the shell sets it before the webview is created

#### Scenario: An explicit user setting is respected
- **WHEN** the environment already sets `WEBKIT_DISABLE_DMABUF_RENDERER`
- **THEN** the shell leaves that value alone

### Requirement: The IPC bridge stays thin and replaceable
The bridge between the rendering layer and `helm-api` SHALL be confined to one clearly identified module, and SHALL contain no product behaviour — no key mapping, no sorting, no filtering, no path manipulation beyond what the API requires.

The escape hatch for R9 is "the same app in a different shell". That hatch is only cheap while the frontend talks to `helm-api` rather than to Tauri specifics, so the thinness of this layer is a requirement rather than a preference.

#### Scenario: Product behaviour lives below the bridge
- **WHEN** the bridge module is inspected
- **THEN** every operation it exposes forwards to a `helm-api` command or query, and none implements behaviour of its own

### Requirement: The shell consumes the core without changing it
This change SHALL NOT require modifications to `helm-core`, `helm-api` or `helm-vfs` to make navigation work. Where a gap is found, it SHALL be recorded as a finding, and any resulting API addition SHALL be held to the `frontend-api` transport-neutrality requirement and its snapshot gate.

A shell that needs the core rewritten to render is evidence that P2 was not achieved; discovering that is a valuable outcome of this change and must not be smoothed over by patching the core quietly.

#### Scenario: A missing capability is surfaced, not worked around
- **WHEN** the rendering layer needs state or an operation the API does not expose
- **THEN** the gap is recorded as a finding rather than reimplemented in the frontend

