## ADDED Requirements

### Requirement: Favorite activations record their outcome
Shared activation SHALL record an outcome only when the activation's source is a saved favorite. Such sources are activation by favorite ID, an unambiguous legacy name, a favorite search result, or an assigned favorite quick key. A success SHALL be recorded when the activated navigation generation is successfully listed, which is the same point at which a recent visit is recorded. A failure SHALL be recorded, with its typed cause, when activation or listing fails because the target or its connection is actually inaccessible. This includes a missing path that leads to a relocation offer. Cancelled sign-ins or prompts, superseded, stale-target and same-folder no-op activations, pick-only resolution and Open once navigations SHALL record nothing. A repeated success SHALL write at most once per favorite per local day, unless a failure was recorded in between. While `favorites.record_health` is false, no health SHALL be recorded. Recording SHALL NOT delay navigation or hold the workspace critical lock, and a recording failure SHALL NOT change the activation result.

#### Scenario: Successful open is recorded once per day
- **WHEN** a local favorite is opened successfully five times on the same day
- **THEN** its state shows that day as the last success and the sidecar was written at most once for those opens

#### Scenario: Cancelled connection records nothing
- **WHEN** a remote favorite's sign-in prompt is cancelled
- **THEN** its recorded health is unchanged

#### Scenario: Failure records its cause
- **WHEN** a local favorite fails to open because access is denied
- **THEN** its state records today as the last failure with the access-denied cause, and the prior last-success day is preserved

#### Scenario: Pick-only resolution is not an open
- **WHEN** a favorite is resolved in pick-only mode for a destination field
- **THEN** no outcome and no identity are recorded

### Requirement: Local favorites capture identity on save and successful open
After a local folder favorite is durably saved, including an edit that changes its target, and after each successful open of one, core SHALL capture its folder identity off the workspace critical lock, with at most one capture per save or activation. The sidecar SHALL be written only when the captured identity or unsupported reason differs from what is recorded for the current target. A capture failure SHALL leave the favorite, the navigation result and any existing identity unchanged. Identity capture SHALL continue while health recording is disabled.

#### Scenario: Upgrade backfills identity on first successful open
- **WHEN** a favorite saved before this change is opened successfully for the first time
- **THEN** its identity, or its unsupported reason, is recorded for the current target

#### Scenario: Unchanged identity causes no write
- **WHEN** a favorite with an up-to-date recorded identity is opened successfully on a day it was already recorded as successful
- **THEN** no sidecar write occurs

### Requirement: A missing local favorite offers a confirmed relocation
When an explicit activation of a local favorite fails because its path or an ancestor is missing, and a valid identity is recorded for the current target, core SHALL run one bounded identity resolution. It SHALL return one of these typed outcomes: relocation offered, in trash, not found (optionally with limited coverage), ambiguous, volume unavailable, volume mismatch, or timed out. A relocation offer SHALL carry the favorite ID, the candidate display path, an opaque token bound to the favorite ID, target digest, store revision, candidate identity and the captured destination intent, and a statement that nothing changed. The whole offer SHALL expire when a newer activation starts, when the favorite is removed or its target changes, when candidate verification fails, or after 5 minutes. A metadata-only favorites revision change SHALL block Update through the ordinary revision conflict while leaving verified Open once available until normal expiry. No outcome SHALL navigate, create a tab or change the favorite before confirmation. Without a recorded identity, the existing missing-folder repair SHALL apply unchanged. Local failure SHALL keep the picker and its query available.

#### Scenario: Renamed folder is offered, not applied
- **WHEN** a favorite's folder was renamed on the same volume and the user explicitly opens the favorite
- **THEN** activation returns a relocation offer naming the new path, and the favorite's stored target and every pane are unchanged

#### Scenario: Declining keeps the favorite as it was
- **WHEN** the user cancels a relocation offer
- **THEN** the favorite keeps its original target, no tab changes, and the ordinary missing-folder repair actions remain available

#### Scenario: Favorite without identity uses ordinary repair
- **WHEN** a favorite on an unsupported volume is missing and is opened
- **THEN** no resolution runs and the result is the existing missing-folder repair state

### Requirement: Relocation confirmation re-verifies before changing anything
Confirming an offer SHALL take the token, a choice of Update and open or Open once, and the expected favorites revision. Core SHALL re-verify the candidate's identity by path before acting. Update and open SHALL change the target through the revision-checked favorite edit, which provides the usual Undo. It SHALL then open the new path in the destination mode captured by the original activation. Open once SHALL open the verified candidate in that mode and leave the favorite unchanged. An expired token, a changed candidate or a failed verification SHALL return a typed stale-offer result with no write and no navigation. An edit revision conflict SHALL return the conflict, perform no navigation, and keep Open once available until the offer expires.

#### Scenario: Candidate moves again before confirmation
- **WHEN** the offered folder is renamed again before the user confirms Update and open
- **THEN** confirmation returns a stale offer, the favorite is unchanged and no pane navigates

#### Scenario: Update is undoable
- **WHEN** the user confirms Update and open and then invokes Undo against the resulting revision
- **THEN** the favorite's original target is restored and the folder on disk is untouched

#### Scenario: Open once leaves the store unchanged
- **WHEN** the user confirms Open once
- **THEN** the captured target tab shows the candidate folder and the favorites store revision is unchanged

#### Scenario: Metadata conflict retains only Open once
- **WHEN** an offer's favorite target is unchanged but another metadata edit changes the favorites revision before Update and open
- **THEN** confirmation returns the revision conflict without updating or navigating, and the same verified candidate remains available for Open once until normal expiry
- **AND** changing or removing that favorite's target invalidates both choices

### Requirement: Browsing favorites performs no identity or health I/O
Opening the picker, searching, filtering, paging, quick menus and pick-only resolution SHALL present recorded health and identity status from already-loaded state. They SHALL perform no file-system, identity, platform or network calls to obtain it. Resolution SHALL start only from an explicit activation of a missing local favorite.

#### Scenario: Search shows health without probing
- **WHEN** 1,000 favorites with recorded health are searched and paged
- **THEN** results include their recorded health and counting doubles observe zero provider, identity and sidecar reads during the queries
