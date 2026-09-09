## MODIFIED Requirements

### Requirement: OS drag handoffs
Helm SHALL export OS-accessible files through native file drag data and accept external OS file drops at a hovered real child directory or, over background/ordinary files, the pane's current directory. External imports SHALL default to copy when the platform does not reliably expose move intent. Export cancellation SHALL not delete sources. Existing internal copy and Shift-move behavior SHALL remain available, with temporary feedback naming the actual destination and no hover-to-open folder navigation. Synthetic parent rows SHALL refuse drops. Core SHALL validate the captured destination and refuse stale/replaced targets rather than redirecting to the pane root.

#### Scenario: Drag to another application
- **WHEN** a local file is dragged from Helm into an editor or upload target
- **THEN** the target receives a native file reference, and cancellation leaves the source untouched

#### Scenario: External drop into a pane
- **WHEN** OS file paths are dropped over a pane
- **THEN** Helm queues a copy to the captured hovered child directory or pane directory according to the drop position and clears drop feedback on every terminal path

#### Scenario: External drop uses the highlighted child
- **WHEN** native OS file paths are dropped on a valid child directory
- **THEN** resulting files land inside that child and retain existing import conflict and ownership semantics
