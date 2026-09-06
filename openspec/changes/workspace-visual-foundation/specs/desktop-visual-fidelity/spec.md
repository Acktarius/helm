## ADDED Requirements

### Requirement: Approved workspace images are binding visual inputs
Desktop redesign changes SHALL conform to design/workspace-refresh/VISUAL-CONTRACT.md and the hashes of daylight-workspace.png, night-workspace.png and appearance-settings.png. They MUST preserve the approved app-owned composition, palette, typography, icon proportions and states. Reference replacement, broad masks or a visually different interpretation MUST NOT count as completion.

#### Scenario: Reference integrity
- **WHEN** a redesign comparison starts
- **THEN** the original image hashes are verified and each compared region identifies its source image and recorded crop.

#### Scenario: A functional but visually different implementation
- **WHEN** functional tests pass but a region's layout, palette, type or control arrangement differs materially
- **THEN** that region fails visual acceptance and the change remains unfinished.

### Requirement: Reference geometry is measured before bulk layout work
The foundation SHALL record reference-manifest.json with image/client coordinates, uniform scale, DPR, region bounds, text metrics, color samples and pinned capture environment. The implementation MUST retain the 18/22/26px density contract unless a concrete measured conflict and alternative are approved by the user. Geometry deviations beyond one CSS pixel after the documented mapping SHALL be corrected or explicitly resolved.

#### Scenario: Row pitch conflicts with existing density
- **WHEN** no consistent scale maps the approved reference and the existing density contract
- **THEN** the conflicting layout decision remains blocked pending the user's choice between measured alternatives; density is not changed silently.

#### Scenario: Region measurement is complete
- **WHEN** bulk layout implementation begins
- **THEN** all named workspace and settings regions have a measured manifest and a real-rendered row/control proof.

### Requirement: Visual comparisons use the real product and retain evidence
Each redesign change SHALL capture its affected regions from the current real Tauri webview using isolated deterministic fixtures. It SHALL retain reference/render crops, overlays, differences, geometry/contrast readings, environment metadata and a verdict per region under the evidence path in the visual contract. CSS screenshot facsimiles or DOM text patches MUST NOT substitute for actual product state.

#### Scenario: Comparison includes all affected regions
- **WHEN** a change reaches its visual completion gate
- **THEN** every affected region has matching reference/render evidence and no unresolved material discrepancy.

#### Scenario: Baseline update cannot hide drift
- **WHEN** a new render fails against its reference or accepted golden
- **THEN** the render is fixed or a concrete user-approved visual change is recorded; the baseline is not overwritten to pass.

### Requirement: Required corrections and additional states remain explicit
The implementation SHALL apply only the visual contract's enumerated factual/platform corrections without a further visual decision. Omitted product controls and inactive/combined interaction states SHALL remain functional and receive supplemental evidence. Runtime platform limitations SHALL be recorded accurately.

#### Scenario: Omitted controls remain present
- **WHEN** the approved main window is implemented
- **THEN** Undo, refresh access, neutral Dark, live bindings and native decorations follow their enumerated correction instead of being removed.

#### Scenario: Missing runtime platform
- **WHEN** a target platform cannot be run on the available host
- **THEN** the report distinguishes verified captures from unverified runtime coverage and does not claim universal pixel equality.
