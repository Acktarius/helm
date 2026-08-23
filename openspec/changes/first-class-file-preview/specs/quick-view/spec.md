# quick-view delta: first-class-file-preview

## MODIFIED Requirements

### Requirement: Quick view toggles an inactive-pane preview overlay

The system SHALL support a quick-view mode that, when enabled, maintains a
dedicated `ViewerSession` (same streaming contract as the internal viewer)
for the file currently under the active-pane cursor. Enabling or disabling
MUST NOT destroy either pane's listing session. When disabled, the quick-view
session MUST be cleared so inactive-pane presentation returns to the normal
listing.

Quick-view enablement SHALL be core-owned `Workspace` state, flipped by
`view.quick_toggle` and reported in the workspace snapshot, so every frontend
derives quick-view rendering from core truth rather than a local flag.
Enablement SHALL persist in the session store (absent in older files means
disabled) and be restored on load.

#### Scenario: Toggle on opens preview for cursor file
- **WHEN** `view.quick_toggle` enables quick view while the active cursor is
  on a readable regular file
- **THEN** a quick-view session is active for that path and a quick-view
  window query returns content for that file

#### Scenario: Toggle off clears preview and keeps listings
- **WHEN** quick view is disabled after being enabled
- **THEN** quick-view queries report no preview session and both panes still
  answer listing window queries for their open directories

#### Scenario: Directory under cursor leaves mode on without preview file
- **WHEN** quick view is enabled and the active cursor is on a directory
- **THEN** quick view remains enabled and there is no successful file preview
  session for that cursor target

#### Scenario: Enablement is workspace state
- **WHEN** `view.quick_toggle` executes
- **THEN** the workspace snapshot reports the flipped quick-view enablement,
  without any frontend-local flag being consulted

#### Scenario: Enablement survives a restart
- **WHEN** quick view is enabled, the session is saved, and the session is
  restored
- **THEN** the restored workspace reports quick view enabled and the
  inactive pane renders the preview for the restored cursor target

#### Scenario: An older session file still loads
- **WHEN** a session file written before the quick-view field existed is
  loaded
- **THEN** the session loads with quick view disabled and no error

### Requirement: Quick view tracks the active cursor live

The system SHALL refresh the quick-view `ViewerSession` to the new path when,
while quick view is enabled, the active-pane cursor moves to another readable
file, so the inactive-pane preview stays live. A consumer following the
cursor through a movement burst SHALL be able to coalesce its window reloads,
and a window answer for a superseded cursor target MUST be identifiable as
such (the answer names its path), so a stale file's content is never
presented as the current preview.

#### Scenario: Cursor move updates preview
- **WHEN** quick view is on and the active cursor moves from file A to file B
- **THEN** a subsequent quick-view window query reflects file B's content

#### Scenario: Burst movement never presents a stale file
- **WHEN** quick view is on and the cursor moves rapidly A → B → C
- **THEN** the presented preview settles on file C, and no window of A or B
  is presented after C's window has been presented
