## ADDED Requirements

### Requirement: Real WebKit proves active-first operation inspection
The existing instrumented desktop harness SHALL drive actual operation commands and Queue/Details controls. It SHALL verify active-before-history, individually addressed actions, independent overall/current-file progress, conflict/recovery routing, retained errors, bounded file windows and dismissal that leaves work running. Assertions SHALL include domain state/file outcomes rather than strings alone. Screenshots SHALL use real controlled operations, not replaced DOM labels or fabricated production state.

#### Scenario: History cannot obscure active work
- **WHEN** the real desktop opens Queue after many terminal jobs and a controlled running/queued pair
- **THEN** Active opens with unfinished work visible without scrolling through History and each valid action targets the correct job

#### Scenario: Detail dismissal does not cancel
- **WHEN** a pointer or keyboard user opens Details, pauses/resumes and closes it
- **THEN** focus returns safely, the operation keeps running and final file contents confirm completion

#### Scenario: Row regrouping cannot cancel the wrong operation
- **WHEN** a neighbor changes state during pointer activation or keyboard navigation
- **THEN** the selected control retains its job identity and no replacement job receives a command

### Requirement: Operations redesign has explicit visual acceptance
Implementation SHALL capture single, two, expanded-many and detail-dialog views at 1280×800 and 1024×768 in Daylight and Night, with supplemental Dark/System, enlarged-text, long-path, keyboard-focus and reduced-motion checks. It SHALL compare operation regions against reviewed references and the written corrections for Overall labels, exact tracks, fixed action slots and truthful fixture data. Evidence SHALL record the current binary/environment and actual e2e results under the operations evidence directory. Original approved shell/settings images MUST remain unchanged and regression goldens SHALL follow visual acceptance rather than replace it.

#### Scenario: Compact queue preserves readable controls
- **WHEN** two operations with long paths are captured at the smallest supported viewport
- **THEN** their controls remain separate, readable and unclipped, with no horizontal document overflow

#### Scenario: Unsupported platform proof is not implied
- **WHEN** runtime captures are available only on Linux
- **THEN** evidence identifies that scope and does not claim Windows/macOS native verification
