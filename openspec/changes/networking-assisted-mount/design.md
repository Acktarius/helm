## Context

ADR-0038 made OS-mounted SMB/NFS the MVP path and rejected Helm invoking a
mount command. Discovery now shows SMB servers, but an unmounted server is an
inert row because discovery does not reveal a share name. Helm already has an
injected, tested system-opener port for local paths and a generic command/query
bridge shared by desktop and CLI.

## Goals / Non-Goals

**Goals:**

- Produce one validated, canonical SMB assistance plan in Rust.
- Let desktop and CLI preview the same URL and platform command.
- Let an explicit action hand the URL to the OS default handler.
- Keep the flow keyboard-complete, testable without LAN/desktop access, and
  honest about what Helm did.

**Non-Goals:**

- SMB protocol access, share enumeration, credentials, automatic mounting,
  mount-state polling, unmounting, or reconnect.
- Assistance for NFS, AFP, WebDAV, FTP, or a manual URL bar.

## Decisions

### A pure platform planner owns URL and command text

`helm-platform` will expose `plan_smb_mount(host, share)` returning an OS label,
canonical URL, and copyable command. It will validate the host/share and
percent-encode the share as one URL segment. This avoids frontend drift and a
new URL dependency while keeping OS-specific policy beside the opener.

Linux displays `gio mount '<url>'`, macOS displays `open '<url>'`, and Windows
displays `explorer.exe "\\\\host\\share"`. These strings are never executed by
Helm. The open action separately passes the validated URL as one argv value to
the OS default handler.

### Extend the existing opener port

`SystemOpener` gains `open_url(&str)` and the fake records/refuses URLs separately
from paths. Production uses the existing platform launcher and does not wait for
the child. A distinct typed error names URL failures without weakening the local
path contract.

### Use one query and one registered command

`Query::SmbMountAssistance { host, share }` returns the bounded plan.
`locations.open_smb_assist` accepts the same fields, rebuilds/validates the plan,
and invokes `SystemOpener::open_url`. Rebuilding at the command boundary prevents
a caller from supplying an arbitrary URL. Both surfaces carry no credentials.

### The discovered row asks for an explicit share

Only an uncorrelated `kind=smb` row opens the modal. The host is read-only and
prefilled; the share is user-entered. The modal queries the plan after valid input,
copies only core's command text through `navigator.clipboard.writeText`, and opens
only through the registered core command. Mounted SMB and all other candidate
kinds preserve their current behavior.

### CLI preview is safe by default

`helm-cli smb-assist <host> <share>` prints stable `os:`, `url:`, and `command:`
lines. `--open` is required to launch the system handler. The CLI calls the same
planner/open method instead of duplicating URL or command rules.

## Risks / Trade-offs

- **OS opener starts but the user cancels auth** → report only that the handler
  started; never claim the share mounted.
- **Clipboard API unavailable or denied** → keep the dialog open and show the
  platform reason; the command remains selectable text.
- **Discovery host is hostile input** → strict host/share validation and argv-only
  launching; no shell evaluation.
- **A share name contains characters outside an URL's unreserved set** → encode
  its UTF-8 bytes in the URL while retaining readable OS command behavior.
- **Windows UNC and SMB URL differ** → display the familiar UNC command but use
  the canonical SMB URL for the handler.

## Migration Plan

This is additive. Generate API snapshots/types, ship the new dialog and CLI path,
and keep the current mounted-location path unchanged. Rollback removes the new
query/command/dialog and restores the unmounted row to inert behavior; no stored
data needs migration.

## Open Questions

None. The user approved the recommended OS-assisted boundary and requested the
remaining plan be completed without further prompts.

