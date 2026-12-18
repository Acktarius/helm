## ADDED Requirements

### Requirement: File panel renders Thumbnail grid and column-set cells
The desktop and terminal file panels SHALL render the cells core attaches to a window: a `Thumbnails` grid on desktop when `WindowResult.thumbnails` is present (ready thumbnails as images, everything else as the file-type icon), and the column set's extra column (`Dimensions` or `Attributes`) when `WindowResult.columns` is present, re-reading the window on `Event::EnrichmentChanged`. The desktop grid SHALL reuse the panel's bounded row window and zero-row-motion rule (ADR-0050), report its grid width per pane with `view.grid_columns`, and preview Up/Down and held-key paging by whole grid rows. The Git status column and branch indicator stay those of `vcs-git-status-badges`.

#### Scenario: Toggling between Details and Thumbnails preserves cursor and selection
- **WHEN** two files are selected and cursor is on `photo.jpg`, and the user toggles `Ctrl+Shift+F1` twice
- **THEN** both selections and the cursor on `photo.jpg` remain intact in both modes
