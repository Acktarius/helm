## ADDED Requirements

### Requirement: Full-width folder sections
Timeline and Grouped SHALL show full-width, non-selectable collapsible headings with counts and file byte totals from the filtered listing. Timeline SHALL omit the Period column. The parent SHALL remain outside the sections. Both layouts SHALL support folding one or all sections without losing marks. Arrow navigation SHALL skip folded entries.

#### Scenario: Collapse and restore
- **WHEN** a section containing a marked file is folded and expanded
- **THEN** the mark remains on that file and the heading stays reachable even when all sections are folded

#### Scenario: Listing spans multiple windows
- **WHEN** the viewport begins in the middle of a section
- **THEN** its heading remains available with the same count and total as at the start of the section

### Requirement: Grouped layout
The desktop picker and CLI SHALL offer Grouped with folders first and file sections by type, case-insensitive extension or size. Files within sections SHALL be newest first. Switching back to an ordinary view SHALL restore the user's sort.

#### Scenario: Change grouping
- **WHEN** the user switches from file type to extension or size
- **THEN** the current tab regroups the same files while retaining visible cursor identity and marks
