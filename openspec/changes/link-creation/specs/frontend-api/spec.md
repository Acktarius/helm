## ADDED Requirements

### Requirement: API exposes create link, link options and link capabilities
`helm-api` SHALL expose additive `CreateLinkArgs` (`kind`, optional `target_form`, optional `name`, optional conflict policy), the `LinkOptions` query and its per-kind result, the `create_symlink`/`create_hardlink`/`create_junction` flags in `LocationCapabilities`, the typed link refusal reasons, and a link-removal undo descriptor. The API schema snapshot SHALL guard these. Every exhaustive consumer (desktop generated types, TUI, CLI) SHALL be updated in the same change.

#### Scenario: API snapshot covers link creation
- **WHEN** `helm-api` schema snapshot tests run
- **THEN** the additive create-link arguments, link-options query, capability flags and refusal reasons match the committed snapshot

#### Scenario: Older clients ignore the additions
- **WHEN** a client built before this change decodes a capabilities payload that includes the link flags
- **THEN** decoding succeeds and its existing fields keep their values
