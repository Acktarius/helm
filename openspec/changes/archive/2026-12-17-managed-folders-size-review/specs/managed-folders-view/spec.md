## ADDED Requirements

### Requirement: Compare managed folders by size

Desktop SHALL open Reclaimable largest first, offer folder, size and age ordering and case-insensitive path filtering across the group, and display a bounded page with relative size bars, an inspector and a separate global review action. Core SHALL order unknowns last, report measured totals and unknown counts separately and preserve the original order when view options are absent.

#### Scenario: Compare across pages
- **WHEN** a large group is filtered or sorted
- **THEN** the window reflects the full matching set, the largest measured folders determine the comparison and the reclaimable summary remains global

#### Scenario: Inspect without changing policy
- **WHEN** a user selects a folder with the mouse or keyboard
- **THEN** the full path, available metadata, reasons and open and keep or release actions remain reachable, including in narrow layouts

#### Scenario: Review with a filter
- **WHEN** the user reviews a plan after filtering or switching groups
- **THEN** Helm reviews the entire plan, requires confirmation before setting aside folders and explains that quarantine does not free disk space
