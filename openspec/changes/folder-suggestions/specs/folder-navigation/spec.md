## ADDED Requirements

### Requirement: Suggested is a bounded folder-query source
When folder suggestions are effectively enabled and active, the combined folder query SHALL include a Suggested source drawn from the in-memory suggestion records. Its display label SHALL be the folder's last path segment, and its searchable text SHALL be the folder's displayable path segments.

With empty text, the All view SHALL show, in this order:

1. favorites in saved order;
2. up to 5 Suggested destinations in suggestion rank order, excluding the targets of favorites and the captured invoking folder;
3. up to 5 session recents not already shown.

A Suggested filter SHALL page through every suggestion with the same default and maximum windows as other filters. Deduplication SHALL use typed target identity, and SHALL add a Suggested badge to a merged result instead of creating a second row. When suggestions are disabled, inactive or empty, no Suggested section, filter results or badges SHALL appear, and the query SHALL behave exactly as without this capability. Callers such as a quick menu SHALL be able to request a smaller Suggested window from the same query. Suggested results SHALL never reorder, hide, duplicate or relabel favorites. Queries SHALL NOT list directories, probe metadata or existence, or start network requests for suggestions.

#### Scenario: Empty All view shows the Suggested section between favorites and recents
- **WHEN** three favorites, eight suggestion records and four session recents exist, and All is queried with empty text
- **THEN** the result lists the favorites in saved order, then the five highest-ranked non-favorite suggestions other than the invoking folder, then the session recents not already shown, with no provider calls

#### Scenario: Favorite target is not suggested twice
- **WHEN** the top-ranked suggestion's folder is also a saved favorite
- **THEN** it appears only as the favorite, at its saved position, and the Suggested section is filled from the next-ranked folders

#### Scenario: Disabled suggestions leave 8b behavior unchanged
- **WHEN** suggestions are effectively disabled and the same queries run
- **THEN** results, ordering and paging equal those produced without any suggestion records

#### Scenario: Small window for a quick menu
- **WHEN** a caller requests the Suggested filter with a window of 3
- **THEN** it receives the three highest-ranked eligible suggestions, the total count and a more flag

### Requirement: Non-favorite search ties use suggestion rank
For nonempty search text, match class SHALL remain the first ranking key and favorite status the second. Favorites SHALL keep saved order among themselves. Among non-favorite results in the same match class, results with a suggestion record SHALL rank by suggestion rank before results without one. Remaining ties SHALL use recent visit sequence, then stable result ID. When suggestions are effectively disabled or inactive, ranking SHALL be exactly the recency-based ranking without suggestions.

#### Scenario: Frequently used folder wins a name tie
- **WHEN** the query is `src`, two non-favorite folders named `src` match equally, and the one visited more over recent weeks was not the most recently visited
- **THEN** the more frequently used `src` ranks first, while any favorite named `src` still ranks above both

#### Scenario: Match quality still dominates
- **WHEN** a weakly matching folder has a high suggestion score and a strongly matching folder has none
- **THEN** the strongly matching folder ranks first

### Requirement: Suggested results behave like other folder results
Activating a Suggested result SHALL use the shared activation modes and captured targets, and SHALL record a visit only through the ordinary successful-visit accounting. Pick-only resolution of a Suggested result SHALL return its typed local destination without recording a visit. Forgetting a folder SHALL also remove it from the current workspace's session recents, so it disappears from every learned source at once. Saved favorites and open tabs SHALL be unchanged. When activating a Suggested-only result fails because the folder no longer exists, the failure SHALL offer Forget and SHALL NOT forget automatically.

#### Scenario: Forget removes the folder from all learned sources
- **WHEN** a folder that is both suggested and a session recent is forgotten
- **THEN** it is absent from Suggested, from Recent and from the suggestions file, while favorites and open tabs are unchanged

#### Scenario: Picking a suggestion does not teach
- **WHEN** a Suggested result is resolved in pick-only mode
- **THEN** its typed destination is returned, and its visit value, last visit and session recents are unchanged

#### Scenario: Missing folder offers Forget
- **WHEN** a Suggested-only folder was deleted outside Helm and the user activates it
- **THEN** the pane stays where it was, the cause is shown with a Forget action, and the record remains until the user chooses Forget or it decays
