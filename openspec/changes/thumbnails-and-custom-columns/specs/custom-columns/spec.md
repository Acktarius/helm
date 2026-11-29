## Purpose

Provides selectable built-in custom column sets (`Default`, `Media`, `Permissions`, `Git`) with lazy visible-window metadata enrichment that never blocks directory listing.

## ADDED Requirements

### Requirement: Tabs select built-in custom column sets with lazy visible-window enrichment
Helm SHALL expose `view.column_set` to select among built-in column profiles (`default`, `media`, `permissions`, `git`) per tab. Base listing entries (`Name`, `Ext`, `Size`, `Modified`) MUST publish without waiting for extra metadata. Non-base columns (`Dimensions`, `Taken`, `Attributes/Mode`, `Git`) SHALL be populated lazily for visible window rows keyed by `(enumeration_epoch, EntryId)` and cancelled on navigation or rescan. Unavailable fields MUST render as empty/unavailable rather than fabricated zeros.

#### Scenario: Media column set hydrates image dimensions lazily for visible rows only
- **WHEN** a tab selects the `media` column set in a directory with 500 images and queries a 30-row window
- **THEN** initial listing completes with zero image reads and lazy enrichment reads headers only for the visible window rows
