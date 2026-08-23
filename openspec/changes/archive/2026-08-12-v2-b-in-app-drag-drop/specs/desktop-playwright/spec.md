## ADDED Requirements

### Requirement: Real WebKit proves in-app cross-pane drag and drop
The Linux real-webview suite SHALL drive in-app drag events against the packaged Tauri WebKit process and assert durable filesystem or fresh-listing effects. It SHALL distinguish copy from move, prove chosen-set behavior, prove invalid drops submit no work, and verify that destination feedback clears. A DOM-only event or class assertion MUST NOT satisfy the file-operation claims.

#### Scenario: Default drop copies and preserves the source
- **WHEN** the suite drags an unselected fixture file to the opposite pane without Shift
- **THEN** the destination contains the same bytes, the source remains, and the destination feedback clears

#### Scenario: Shift-drop moves the source
- **WHEN** the suite Shift-drops a distinct fixture file onto the opposite pane
- **THEN** the destination contains the same bytes, the source no longer exists, and the queue reaches a terminal successful state

#### Scenario: A selected set moves together
- **WHEN** the suite selects multiple fixture entries and drags within that chosen-set state
- **THEN** the destination observes every selected entry through the existing copy/move job path

#### Scenario: Invalid drop has no domain effect
- **WHEN** the suite attempts a same-pane or stale-tab drop
- **THEN** fresh listings and fixture storage show that no source or destination entry changed
