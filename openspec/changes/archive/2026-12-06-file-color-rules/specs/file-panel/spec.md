## ADDED Requirements

### Requirement: Rows render the core-reported file colour with defined precedence
The desktop pane SHALL render a row's `file_color` slot by exposing the slot as a row attribute styled through the theme's `--file-color-<slot>` role. The colour SHALL apply to the name and extension text only. It MUST NOT be computed in the frontend, written as an inline or literal colour, applied to icons, Git markers, the pending-cut badge, the Size or Modified cells, the selection fill or the cursor indicator, or animated. Text colour precedence SHALL be, highest first: selection text (including soft selection), Git ignored dimming when enabled, the file colour slot, then the entry-kind default. Hidden and pending-cut opacity SHALL compose with whichever colour wins. The parent entry SHALL never show a file colour.

#### Scenario: Selected coloured row shows selection text
- **WHEN** a row with slot `red` is selected
- **THEN** its name renders in the selection text role, and after it is deselected it renders in the `red` slot role

#### Scenario: Cursor and colour coexist
- **WHEN** the cursor rests on a row with slot `green`
- **THEN** the cursor outline or bar renders unchanged and the name keeps the `green` slot role

#### Scenario: Git ignored dimming outranks a rule colour
- **WHEN** Git ignored dimming is enabled and an ignored file also matches a rule
- **THEN** the row renders in the ignored dimming treatment and its Git marker is unchanged

#### Scenario: No frontend evaluation
- **WHEN** panel source is inspected
- **THEN** no rule matching, glob, size or age logic exists in the frontend, and colours come only from `Row.file_color`

### Requirement: Panes refresh age-based colours once at the reported time
When a window carries `file_colors_recheck_at`, the pane SHALL keep at most one pending re-query for that time, armed no sooner than 60 seconds from now. It SHALL replace that re-query on every new window and clear it on navigation, tab close or unmount. The re-query SHALL use the ordinary window query, and unchanged rows SHALL NOT remount. On `FileColorsChanged` the pane SHALL re-query its window. Without a recheck time, the pane SHALL arm nothing.

#### Scenario: One deadline, not a tick
- **WHEN** a pane shows rows whose colour changes in 5 minutes and the user does nothing
- **THEN** exactly one window re-query is issued at that time, and no periodic refresh runs before or after it

#### Scenario: Navigation clears the deadline
- **WHEN** the user navigates away before the recheck time
- **THEN** the pending re-query is cancelled and the new folder's window decides whether to arm a new one
