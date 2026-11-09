## ADDED Requirements

### Requirement: Folder search includes the invoking folder's project places
The core folder query SHALL include, as source Project, the places of the active project discovered for the captured invoking folder, read only from the discovery cache. Each project result SHALL carry a stable result identity derived from its project root and target, its label, optional group, project-relative target, absolute logical destination, and the project root's folder name. Search SHALL match label, group, target segments and the project root's folder name under the same word rules as favorites. With empty text, All SHALL list favorites in saved order, then project places in file order, then up to five recents not already represented. A Project filter SHALL return only project results. The query SHALL report the invoking pane's project status alongside results. Completion of discovery after a query SHALL be an invalidation that frontends apply without moving an established selection. Each pane SHALL use its own invoking folder's project.

#### Scenario: Project entry found by search
- **WHEN** the invoking folder is under `/work/helm` whose project file has a place labeled `Release build` targeting `target/release`, and the query is `release`
- **THEN** a Project result for `/work/helm/target/release` is returned with the project name `helm` and no provider call occurs

#### Scenario: Empty All view keeps favorites first
- **WHEN** the picker opens with empty text inside a project that has three places
- **THEN** saved favorites appear first in saved order, followed by the three project places in file order, followed by at most five unrepresented recents

#### Scenario: Picker opened before discovery finishes
- **WHEN** the query runs while the invoking pane's project status is pending and discovery then completes
- **THEN** the first response reports pending with no project results, a later response adds them, and the user's selected result identity is unchanged

#### Scenario: Two panes, two projects
- **WHEN** the left pane is inside project `alpha` and the right pane inside project `beta`
- **THEN** a query captured for the right pane returns only `beta` places

### Requirement: Project results rank and deduplicate predictably
Ranking SHALL order by match class first, then by source in the order Favorite, Project, Recent, Open tab, then by saved order, file order or recent visit sequence, then by stable identity. A project result whose typed logical target equals a favorite's target SHALL merge into one result with the favorite's identity, label, quick key and activation, plus a Project source badge. A project result whose target equals a recent SHALL merge into the project result with a Recent badge. Open tabs records SHALL remain distinct. Deduplication SHALL NOT canonicalize or lowercase targets.

#### Scenario: Favorite and project place share a target
- **WHEN** `/work/helm/docs` is a saved favorite labeled `Helm docs` and also a project place labeled `Docs`
- **THEN** one result appears, identified and activated as the favorite, badged as Favorite and Project

#### Scenario: Exact project label outranks a weak favorite match
- **WHEN** the query `logs` exactly matches a project label and only fuzzily matches a favorite
- **THEN** the project result ranks above the favorite

#### Scenario: Case-different targets stay distinct
- **WHEN** a project place and a favorite differ only by case on a case-sensitive local file system
- **THEN** both results remain separate

### Requirement: Project places activate through shared navigation after the link check
Activating a project result SHALL use the shared folder activation and every destination mode (current tab, new tab, other pane, new tab in other pane) with captured pane/tab identities. Before any navigation, core SHALL re-resolve the result against the current cached project of the captured folder and run the project link check; a result whose project root or target is no longer offered SHALL return a typed stale error, and a refused or missing target SHALL return its typed error, each without changing panes, tabs, selections, history or recents. Pick-only resolution of a project result SHALL return its logical destination with project provenance (project root and relative target) and SHALL make no provider calls; core SHALL expose the project link check as a separate verification that destination consumers can run before acting on a picked project destination.

#### Scenario: Open in other pane preserves the source
- **WHEN** a project place is opened into the other pane while the source pane has a selection
- **THEN** the other pane lists the target and the source folder, selection and focus are unchanged

#### Scenario: Entry removed after the query
- **WHEN** the project file is edited to remove a place and reloaded before that place's result is activated
- **THEN** activation returns the typed stale error and no pane changes

#### Scenario: Pick-only does not probe
- **WHEN** a caller resolves a project result in pick-only mode
- **THEN** it receives the logical destination with project provenance, no provider call occurs and no pane state changes
