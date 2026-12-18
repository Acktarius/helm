## ADDED Requirements

### Requirement: Desktop compares directory entries side by side
The desktop SHALL align left and right observations by relative path, show the kind, available size and modified time, and place the proposed action and classification between them. The view SHALL identify each root and scan count, distinguish missing from unreadable entries, clarify the scope of result filters and keep full-plan approval separate from row edits.

#### Scenario: Review and change a direction
- **WHEN** a user inspects an entry and chooses a different valid direction or Skip
- **THEN** the desktop sends the override for that path, warns when replacing a newer file and requires a fresh preview before applying

#### Scenario: Compare a partial tree
- **WHEN** either side reaches the scan limit
- **THEN** the desktop explains that the comparison is incomplete, suggests narrowing the scan and prevents editing or applying the partial result

#### Scenario: Review the whole plan
- **WHEN** the user previews changes while inspecting a subset
- **THEN** the desktop identifies the totals as covering the full plan and distinguishes overwrites, Trash and permanent deletion before approval
