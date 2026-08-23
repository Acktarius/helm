# selection-model delta — feed no longer mutates selection

## REMOVED Requirements

### Requirement: Feeding find hits into the selection replaces a superseded selection
**Reason**: `find.feed_to_listbox` no longer adds hits to the pane selection;
it switches the active tab to find-results mode (see the find-files spec).
Selection in find-results mode stays empty and `select.*` commands are no-ops
over the overlay, so no selection/epoch interaction remains to specify.
