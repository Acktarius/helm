## ADDED Requirements

### Requirement: Visible Find progress and duration
Find SHALL show elapsed time for the submitted search and keep its final duration with the outcome. It SHALL distinguish files processed from hits, label provisional totals and limit remaining-time estimates to known work.

#### Scenario: More folders remain
- **WHEN** the search is still discovering files
- **THEN** the display identifies the discovered count as provisional and does not claim a whole-search percentage

#### Scenario: No hits
- **WHEN** a search finishes without matches
- **THEN** the no-match status includes its duration
