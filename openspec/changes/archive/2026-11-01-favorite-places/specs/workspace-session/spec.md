## ADDED Requirements

### Requirement: View presets apply once when a favorite activation arrives
When a favorite activation navigates a tab to a target that carries a preset, or creates a tab there, the workspace SHALL apply the preset's sort, filter and hidden-entry visibility to that arrival listing. This applies to a single folder, a pair side or a group entry, in any destination mode. Preset fields SHALL override the defaults the tab would otherwise receive, including configured `[panel]` defaults for a created tab. Absent fields SHALL leave those defaults in effect. The first listing window observed after the activation SHALL already reflect the preset.

An activation can reach a tab already at its target, either as the same-folder current tab or as a reused tab. If the target has a preset, the workspace SHALL apply the preset to that tab's live listing in place, without a new listing, history entry or selection change. If the target has no preset, the existing same-folder behavior SHALL remain a no-op.

A preset SHALL belong to the activation, not to the folder:
- Arriving at the same folder by any other means SHALL NOT apply it. Other means include typed paths, breadcrumbs, parent or child navigation, Back and Forward, and Locations.
- Navigating the tab away SHALL give the next folder the view it would have had if the preset had never been applied.
- Session restore SHALL NOT reapply presets; restored tabs keep their saved view under the existing rules.

Applying a preset SHALL NOT change settings, the favorite record or any other tab. It SHALL NOT add listing, metadata or network I/O beyond the navigation itself.

#### Scenario: Arrival uses the preset
- **WHEN** a favorite with preset sort `mtime` `desc`, filter `.log` and hidden entries shown is opened in a new tab while the configured default sort is `name` `asc`
- **THEN** the new tab's first window is ordered by modification time descending, contains only matching names, includes hidden entries, and pane chrome reports that sort and filter

#### Scenario: Leaving the folder drops the preset
- **WHEN** the user enters a subfolder from a tab that arrived through a filtering preset
- **THEN** the subfolder listing has no preset filter, and its sort and hidden visibility are what that navigation gives without a preset

#### Scenario: Other routes into the folder do not apply it
- **WHEN** the user returns to the preset folder with Back or by typing its path
- **THEN** the listing uses the ordinary view for that navigation, and no preset field is applied

#### Scenario: Re-activating in place reapplies the preset
- **WHEN** a preset favorite is activated for a tab already showing its folder, after the user changed that tab's sort and marked files
- **THEN** the preset sort is applied again, the marked files stay marked, and no history entry is added

#### Scenario: Restore does not reapply
- **WHEN** a session is saved while a tab shows a preset folder, the user later changes that tab's sort, and the session is restored
- **THEN** the restored tab keeps the saved view under the existing session rules, and the preset is not applied again

### Requirement: Newest-file landing places the cursor once the arrival listing completes
A preset with a `newest-file` landing SHALL place the cursor after the arrival listing completes. The cursor SHALL go on the visible non-folder entry with the latest modification time, after the preset's filter and hidden-entry rules have been applied. Ties SHALL resolve to the entry that comes first in the current view order. Entries without a modification time SHALL NOT be eligible. When no entry is eligible, the ordinary arrival landing SHALL apply.

The landing SHALL be computed from the listing already in memory, in one pass, with no provider calls. It SHALL NOT override a cursor the user placed while the listing was streaming. It SHALL be dropped if the tab navigates elsewhere, or if the listing fails or is cancelled before it completes.

When an activation reapplies the preset in place, the landing SHALL run against the current listing and SHALL NOT change the selection.

#### Scenario: Cursor lands on the newest file
- **WHEN** a folder with subfolders and files modified at different times is opened through a `newest-file` preset
- **THEN** after the listing completes, the cursor is on the most recently modified visible file, not on a folder

#### Scenario: User movement wins over a pending landing
- **WHEN** the user moves the cursor while the arrival listing is still streaming
- **THEN** the landing does not move the cursor once the listing completes

#### Scenario: No eligible file uses the ordinary landing
- **WHEN** the preset folder contains only folders, or the preset filter hides every file
- **THEN** the cursor uses the ordinary arrival landing, and no error is raised

#### Scenario: Failed listing leaves no stale landing
- **WHEN** a remote arrival listing fails, and the tab is later navigated to another folder
- **THEN** no newest-file landing is applied to either listing
