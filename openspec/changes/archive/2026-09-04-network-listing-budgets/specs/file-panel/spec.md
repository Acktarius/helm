## MODIFIED Requirements

### Requirement: Listing lifecycle stays visible and truthful
Panel presentation SHALL derive Streaming, Slow, Stalled, Cancelled, Failed,
rows, and total from one existing bounded `WindowResult`; failure/listing error
SHALL win over stale rows and use an alert, Slow SHALL differ from ordinary
Streaming, and Complete SHALL select ready or empty. Nonfailure match/status
uses the pane's one polite region.

Stalled and Cancelled MUST NOT be presented as failures: neither carries a
listing error, and presenting either through the error alert would report a
wait or a user action as a fault.

#### Scenario: Failure wins over landed rows
- **WHEN** `WindowResult` reports Failed or listing error after rows land
- **THEN** the panel presents an alert rather than implying completion

#### Scenario: Slow and streaming remain distinct
- **WHEN** enumeration is Slow or incomplete Streaming
- **THEN** the panel presents the corresponding status without claiming completion

#### Scenario: Stalled is not an error
- **WHEN** `WindowResult` reports the stalled phase
- **THEN** the panel presents the stalled status and working indicator, and does not render the error alert

#### Scenario: Cancelled is not an error
- **WHEN** `WindowResult` reports the cancelled phase
- **THEN** the panel presents a cancelled status with retry, and does not render the error alert

#### Scenario: Slow empty directory reads as empty
- **WHEN** enumeration completes with zero rows after having passed the stall threshold
- **THEN** the panel presents its empty-directory state rather than any error or wait state

## ADDED Requirements

### Requirement: A quiet in-panel indicator shows that a listing is progressing
The panel SHALL present a small indeterminate indicator centred in the affected
pane's file-list viewport from the initial Loading or Streaming phase through
Slow and Stalled. It SHALL remain visible until enumeration reaches Complete,
Failed, or Cancelled, so a pane never looks blank while its directory is being
read.

The indicator SHALL be visually bounded and unobtrusive rather than stretching
across or displacing the pane. Rows that land before completion SHALL remain
visible beneath the centred overlay. Motion SHALL be limited to the indicator
and SHALL become static under `prefers-reduced-motion`.

#### Scenario: Indicator appears while a listing is unfinished
- **WHEN** enumeration is Loading, Streaming, Slow, or Stalled
- **THEN** the panel renders the indeterminate working indicator

#### Scenario: Indicator remains until a terminal outcome
- **WHEN** rows land while enumeration is still unfinished
- **THEN** the panel retains the rows and continues presenting the centred indicator until Complete, Failed, or Cancelled

#### Scenario: Terminal listing shows no indicator
- **WHEN** enumeration is Complete, Failed, or Cancelled
- **THEN** the panel does not render the working indicator

#### Scenario: Reduced motion suppresses animation
- **WHEN** the working indicator is rendered and reduced motion is preferred
- **THEN** the indicator presents without animation while remaining visible

### Requirement: A stalled listing can be cancelled from the pane
The panel SHALL present a Cancel control whenever enumeration is Stalled, and
SHALL NOT present it in any other state. Activating it SHALL dispatch the typed
cancel-listing command for that pane's active tab.

The Cancel control SHALL sit with the centred loading presentation rather than
occupying the full pane width or displacing the file list.

Cancel SHALL be reachable as a pane control only; this requirement adds no
command registry entry and no key binding.

#### Scenario: Cancel appears only when stalled
- **WHEN** enumeration is Streaming or Slow
- **THEN** no Cancel control is presented

#### Scenario: Cancel dispatches the typed command
- **WHEN** enumeration is Stalled and the Cancel control is activated
- **THEN** the panel dispatches the cancel-listing command addressed to that pane's active tab

### Requirement: Failed and cancelled listings offer retry
The panel SHALL present a Retry control in both the Failed and Cancelled states.
Activating it SHALL re-open the pane's active tab through the existing refresh
path, so a user who hit a provider error or cancelled a slow share can try again
without leaving the pane.

The Failed state SHALL present its typed listing error alongside Retry rather
than the error text alone.

#### Scenario: Retry offered after a provider failure
- **WHEN** the panel is in the Failed state
- **THEN** it presents the listing error together with a Retry control

#### Scenario: Retry offered after a cancel
- **WHEN** the panel is in the Cancelled state
- **THEN** it presents a Retry control

#### Scenario: Retry re-opens the tab
- **WHEN** the Retry control is activated
- **THEN** the panel issues the existing pane refresh, replacing the failed or cancelled listing with a fresh enumeration

### Requirement: A cancelled listing offers a safe way back
The Cancelled state SHALL remain in the current pane, retain any rows that had
already landed, and present a quiet centred "Loading stopped" state with Retry
and Back actions. Back SHALL use the existing addressed `nav.history_back`
command so it returns to the previous directory when one exists. If the tab has
no back-history entry, Back SHALL safely leave the cancelled pane in place.

The panel SHALL NOT navigate automatically when Cancel is activated: an
automatic jump would discard the user's context and hide which load was
stopped.

#### Scenario: Cancel retains context and offers recovery
- **WHEN** a user cancels a stalled listing after some rows have landed
- **THEN** those rows remain visible and the centred stopped state offers Retry and Back

#### Scenario: Back returns to the previous directory
- **WHEN** a cancelled tab has a back-history entry and the user activates Back
- **THEN** the pane navigates to that previous directory through `nav.history_back`

#### Scenario: Back with no history is safe
- **WHEN** a cancelled tab has no back-history entry and the user activates Back
- **THEN** the pane remains on the cancelled directory without reporting an error
