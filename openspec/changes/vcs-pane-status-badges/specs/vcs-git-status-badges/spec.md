## ADDED Requirements

### Requirement: Pane badges distinguish new entries and status colors

File panes SHALL show a blue N for untracked files and entirely untracked folders, green for added, amber for modified, violet for copied or renamed, and a red ! for conflict. Versioned folders SHALL retain a neutral changed-descendant count.

#### Scenario: Mixed listing

- **WHEN** A pane contains a tracked folder with a new child and an entirely untracked folder
- **THEN** the tracked folder shows a count and the untracked folder shows N
