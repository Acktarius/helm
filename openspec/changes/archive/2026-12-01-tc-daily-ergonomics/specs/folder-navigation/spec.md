## ADDED Requirements

### Requirement: Inactive pane can match the active pane's current route
Helm SHALL expose `nav.match_other_pane` to open the active pane's current typed route in the inactive pane's active tab without switching pane focus. When the active pane is showing a non-directory overlay (such as find results), the inactive pane SHALL navigate to the active tab's underlying folder route.

#### Scenario: Inactive pane navigates to active pane directory
- **WHEN** the active left pane is at `/work/src` and the inactive right pane is at `/tmp`, and `nav.match_other_pane` is dispatched
- **THEN** the inactive right pane opens `/work/src` and focus stays on the left pane
