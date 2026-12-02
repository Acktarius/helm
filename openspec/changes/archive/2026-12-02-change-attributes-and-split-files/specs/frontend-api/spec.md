## ADDED Requirements

### Requirement: API exposes ChangeAttributes, SplitFile, and CombineFiles commands
`helm-api` SHALL expose additive `ChangeAttributesArgs`, `SplitFileArgs`, `CombineFilesArgs`, and provider attribute-capability flags in `LocationCapabilities`, guarded by the API schema snapshot.

#### Scenario: API snapshot covers attributes and split/combine commands
- **WHEN** `helm-api` schema snapshot tests run
- **THEN** the additive command and capability shapes match the committed snapshot
