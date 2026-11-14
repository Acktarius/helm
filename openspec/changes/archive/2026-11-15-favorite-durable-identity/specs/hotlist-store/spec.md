## ADDED Requirements

### Requirement: Favorite state lives in a machine-local sidecar
The core SHALL keep recorded favorite identity and health in a versioned TOML sidecar beside the resolved favorites store, named after the store's file stem with a `-state.toml` suffix (default `data_dir()/hotlist-state.toml`; a `HELM_HOTLIST_FILE` of `/x/fav.toml` uses `/x/fav-state.toml`). Records SHALL be keyed by stable favorite ID. Each record SHALL hold an optional identity bound to a digest of the favorite target it was captured for, an optional typed identity-unsupported reason, and optional health: last success day, last failure day, last failure cause, and which outcome was latest. A missing sidecar SHALL load as empty state without creating a file. Writing the sidecar SHALL NOT modify the favorites store file or change its revision. Favorite export, import, and any sharing of favorites SHALL exclude the sidecar. The core crate SHALL ship a checked example and a schema description for the sidecar.

#### Scenario: Recording state leaves the favorites store untouched
- **WHEN** an outcome or identity is recorded while a manager draft holds the current store revision
- **THEN** the favorites store bytes and revision are unchanged and saving that draft raises no conflict

#### Scenario: Custom store path keeps its own sidecar
- **WHEN** `HELM_HOTLIST_FILE` names a different favorites file
- **THEN** state is read from and written to the sidecar beside that file, not to the default data-directory sidecar

#### Scenario: Missing sidecar is fresh state
- **WHEN** no sidecar exists
- **THEN** every favorite loads with no recorded health or identity, all favorites remain usable, and no file is created until state is recorded

### Requirement: Favorite state is bounded and merges monotonically
The sidecar SHALL hold at most 10,000 records and at most 4 MiB. Failure causes SHALL come from a closed documented set. Days SHALL be local calendar dates. Writers SHALL serialize reload/merge/write under a sidecar lock separate from the favorites store lock, with a bounded wait of 2 seconds, a unique temporary sibling and atomic replacement. A merge SHALL keep the later day for each health field and the most recent identity capture, so concurrent writers never replace newer recorded state with older state. A write SHALL prune records whose favorite IDs are absent from the currently loaded, valid favorites revision. When the favorites store failed to load, no record SHALL be pruned. Exceeding a bound SHALL drop the new update with a diagnostic; it SHALL NOT truncate existing records.

#### Scenario: Concurrent recorders keep both outcomes
- **WHEN** two workspace processes record outcomes for different favorites at the same time
- **THEN** a fresh load contains both records

#### Scenario: Removed favorite's state is pruned
- **WHEN** a favorite is removed and a later state write occurs against the valid store revision without it
- **THEN** that favorite's record is absent from the sidecar

#### Scenario: Store failure prevents pruning
- **WHEN** the favorites store cannot be loaded and state is written
- **THEN** no existing sidecar record is removed

### Requirement: Favorite state failures never block favorites
A malformed or oversized sidecar SHALL be preserved under a documented `.corrupt` sibling name, replacing any older preserved copy. Loading SHALL then continue with empty state and a diagnostic. A sidecar declaring a newer unsupported version SHALL be left untouched, and state recording SHALL be disabled for that session with a diagnostic. A lock timeout or write failure SHALL drop only the pending state update. None of these SHALL change favorites, navigation outcomes or favorites-store mutations.

#### Scenario: Corrupt sidecar is set aside
- **WHEN** the sidecar contains invalid TOML
- **THEN** it is preserved as the `.corrupt` copy, favorites load and open normally, and health starts empty with a diagnostic

#### Scenario: Newer sidecar is not downgraded
- **WHEN** an older build loads a sidecar written with a newer version
- **THEN** the file is not rewritten or renamed and that build records no state

### Requirement: Recorded identity applies only to the target it was captured for
An identity SHALL be used only while its target digest equals the digest of the favorite's current target. After the target is edited in the manager, changed by an external edit, or updated by relocation, an old identity SHALL be ignored for resolution and replaced by the next capture. Remote, unresolved-legacy and other non-local targets SHALL never carry an identity.

#### Scenario: Edited target cannot relocate to the old folder
- **WHEN** a favorite's path is edited to another folder that later goes missing
- **THEN** opening it does not offer the previously identified folder as a relocation

#### Scenario: Remote favorite has no identity
- **WHEN** a saved-connection favorite is opened successfully
- **THEN** its state may record health but never an identity
