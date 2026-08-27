# desktop-shell delta — perf-scroll-and-flicker

## ADDED Requirements

### Requirement: Held movement keys coalesce instead of shedding

Auto-repeat of a bare movement chord (Up, Down, PgUp, PgDn, Home, End,
outside any pending multi-chord sequence) SHALL NOT be dropped. While a
movement dispatch is in flight, further bare movement presses SHALL be
absorbed into an ordered queue. Adjacent relative presses in the same
direction SHALL combine into one multi-row run (arrow presses contribute one
row and paging presses contribute the pane's current page size); a direction
change starts a new run. Home/End SHALL discard queued movement before the
absolute jump, while movement after it remains ordered. The queue SHALL drain
to commands whose end state equals executing the delivered presses
sequentially, including clamp behavior at list edges. Movement never
continues on a timer: the drain is bounded by presses already delivered, and
an ordinary one-direction hold stops after at most the in-flight dispatch and
one combined run.

The shell SHALL resolve a bare movement chord against core at most once per
physical key hold: the first resolution that names a command MAY be reused
for subsequent auto-repeat of the same chord until that key is released, the
window loses focus, or a non-movement key intervenes. Resolutions answering
`Pending` or `Unbound` are never cached.

The optimistic cursor preview SHALL cover paging as well as arrow steps, and
SHALL step for absorbed presses at the moment they are absorbed, so the
rendered highlight advances at input rate while dispatches coalesce.

#### Scenario: A held key advances by every press

- **WHEN** several bare movement presses of the same chord are delivered
  while one movement dispatch is in flight
- **THEN** the following same-direction run moves the cursor by their combined effect —
  no press is discarded

#### Scenario: Releasing the key stops the cursor promptly

- **WHEN** a held movement key is released after a burst of auto-repeat
- **THEN** the cursor finishes only the already-delivered queue, with an
  ordinary one-direction hold requiring at most one combined run after the
  in-flight dispatch and no timer-driven continuation

#### Scenario: One resolve round trip per hold

- **WHEN** a bare movement chord auto-repeats through a hold
- **THEN** the chord is resolved against core once for that hold and the
  cached command is reused for the repeats

#### Scenario: Paging previews immediately

- **WHEN** PgUp or PgDn is pressed
- **THEN** the optimistic preview steps by the pane's page size before the
  dispatch round trip completes

#### Scenario: Multi-chord sequences and non-movement keys are untouched

- **WHEN** a movement key arrives while a multi-chord prefix is pending, or a
  non-movement chord arrives during a movement burst
- **THEN** it takes the ordinary resolve-and-execute path — never absorbed,
  never served from the hold cache
