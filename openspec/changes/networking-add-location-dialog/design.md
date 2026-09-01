## Context

The desktop already has three proven pieces: a pane-anchored Locations menu, a `ConnectionsController` and manager for secret-free SFTP persistence, and pure SMB assistance controllers over the core planner/opener. Manual SFTP entry is buried in the connection manager, while manual SMB entry has no visible start point unless discovery finds a host. The change joins those pieces in the frontend; it does not add a provider or API.

## Goals / Non-Goals

**Goals:**

- Give both panes a visible manual-add entry through the existing Locations menu.
- Use one native modal for SFTP and SMB with an explicit type selector and fields that remain visible after address parsing.
- Keep current security boundaries: no SFTP password in persisted form state and no SMB credentials or mount execution in Helm.
- Reuse current controller/query/command paths and keep discovery as a prefill source only.
- Prove the routing and domain side effects through the existing desktop autorun harness.

**Non-Goals:**

- NFS, WebDAV, FTP, or an in-app SMB provider.
- A new shared API command, schema, config format, or dependency.
- Replacing the connection manager's edit, delete, connect, disconnect, host-key, or password workflows.
- Claiming that an SMB URL handoff mounted a share.

## Decisions

### Add a focused modal instead of widening the connection manager

Create a small `AddNetworkLocationOverlay` with a pure controller/helper module. The connection manager remains the place for managing saved SFTP entries; the new modal handles initial SFTP save and SMB assistance. This keeps the type choice clear and avoids mixing an SMB form into a list whose rows and mutations are SFTP-only.

Alternative considered: turn the whole connection manager into a typed SFTP/SMB manager. Rejected because SMB has no Helm-owned saved record or lifecycle, so presenting it beside editable saved connections would imply ownership Helm does not have.

### Route every supported setup start through the same draft

The shell owns a nullable draft `{ type, prefill }`. The Locations footer opens an empty SFTP draft, a discovered SFTP row opens an SFTP draft with nickname/host/port, and an unmounted discovered SMB row opens an SMB draft with host. A correlated mounted SMB row still opens immediately. This gives one production caller and keeps discovery non-mutating.

### Parse shortcuts into normal fields, never into an opaque connection string

A pure parser accepts `sftp://user@host[:port][/root]`, `smb://host/share`, and UNC `\\host\share`. A successful parse switches the selected type and fills the normal fields; the user can review and edit every value before an action. Invalid or unsupported input produces an inline error and dispatches nothing. URL passwords are refused so secrets do not enter address state.

### Reuse the existing domain controllers

SFTP submit feeds a dedicated `ConnectionsController` with the visible form and calls its existing `save()` path. SMB preview/copy/open uses `createSmbMountAssistanceController`, `createSmbMountActionGate`, `copySmbMountCommand`, and `openSmbMountAssistance`. The modal owns only presentation, draft selection, and sequencing; core continues to validate the SMB endpoint and produce the exact OS handoff.

### Keep actions explicit

The SFTP primary action is **Save SFTP connection**. Connecting remains an explicit follow-up from the Locations menu or connection manager, where the existing password and host-key flows already live. SMB requires **Preview** before copy/open. This avoids silently saving, authenticating, or launching an OS handler from pasted text.

## Risks / Trade-offs

- [The modal could duplicate controller state rules] → Keep parsing and type selection in a pure helper, inject and call the existing SFTP/SMB controllers, and test delegation rather than reimplementing persistence or planner validation.
- [A pasted URL could smuggle credentials] → Reject any URL containing a password and never add a password field to the draft.
- [Changing type during an async SMB request could show stale feedback] → Dispose or invalidate the SMB controller/action gate when the draft type or endpoint changes; cover out-of-order completion in unit tests.
- [The new footer could disturb menu keyboard navigation] → Keep it as a native button outside both listboxes; Tab reaches it, while existing arrow/type-ahead behavior remains scoped to rows.
- [SFTP save does not connect immediately] → Label the action precisely and keep the newly saved item available through the existing connect flow; do not imply a live mount.
