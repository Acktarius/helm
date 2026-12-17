## ADDED Requirements

### Requirement: Find uses explicit history and scannable results
The desktop SHALL preserve Search, Advanced and Saved searches and the split layout. A fresh Find SHALL focus File name with a thin blue outline, request no browser autocomplete and show history only on request. Selecting history SHALL populate the draft without submitting. The bounded results list SHALL emphasize names above locations with file type cues, aligned sizes and modification dates, readable selection, and highlighted matches and available content excerpts. Sort, refine, source, preview and folder recheck SHALL remain accessible.

#### Scenario: Focus and recall
- **WHEN** a user opens a fresh Find and requests history
- **THEN** the focused name field initially has no suggestions and the explicit history control exposes recent searches or the history opt-in

#### Scenario: Compare submitted matches
- **WHEN** the user inspects a page of results and edits the draft
- **THEN** rows keep their submitted match context and selection until another search runs
