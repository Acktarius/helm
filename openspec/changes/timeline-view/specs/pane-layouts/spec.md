## ADDED Requirements

### Requirement: Timeline folder view
The desktop picker and CLI SHALL offer Timeline for folder listings. Timeline SHALL keep the parent and folders first and order dated files by descending modification time. Core SHALL attach a group for each returned entry using local calendar dates. Groups SHALL NOT add selectable entries.

#### Scenario: Review recent files
- **WHEN** a user runs `view.timeline` or selects Timeline
- **THEN** dated files appear newest first in non-overlapping groups for Today, Yesterday, This week, Last week, This month, Last month and Older
- **AND** future dates and unknown dates have distinct labels

#### Scenario: Resume an ordinary view
- **WHEN** the user switches from Timeline to another layout
- **THEN** the previous sort, cursor identity and marks are retained
- **AND** choosing an explicit sort while in Timeline returns to Details with that sort
