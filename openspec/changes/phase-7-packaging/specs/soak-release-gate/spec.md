## MODIFIED Requirements

### Requirement: Release rule consumes the soak exit code
`docs/soak.md` SHALL record the release rule: a release tag requires a green
`helm-cli soak all --profile full --check` run on reference hardware, evidenced by
its JSONL report recorded in that document's calibration section. The rule SHALL be
stated as a **human process gate** before cutting the tag. Packaging / release
CI (`release.yml`) SHALL NOT be required to re-run or mechanically enforce
full-profile soak (runners lack reference-hardware disk and time); the packaging
workflow MAY remind operators of the prerequisite in Release notes without
failing builds for missing soak evidence. A future optional mechanical check
(e.g. verifying a recorded calibration entry) remains allowed but is not
required by this capability.

#### Scenario: Calibration entry backs the rule
- **WHEN** the full-profile suite runs green on reference hardware
- **THEN** `docs/soak.md` gains a dated calibration entry with the report's metrics and host provenance

#### Scenario: Packaging CI does not substitute for soak
- **WHEN** an operator reads the release rule in `docs/soak.md`
- **THEN** the text makes clear that GitHub Actions packaging builds do not
  replace the full-profile soak requirement on reference hardware
