## ADDED Requirements

### Requirement: view.quick_toggle is registered
The command registry SHALL include `view.quick_toggle` with a human-readable
title, category, and schemars-backed argument schema (empty / null args
acceptable). Quick view MUST be reachable through this registered command.

#### Scenario: view.quick_toggle is invokable by id
- **WHEN** `view.quick_toggle` is dispatched
- **THEN** quick-view mode flips between enabled and disabled

#### Scenario: Fuzzy finds quick view
- **WHEN** the registry fuzzy matcher is queried with a subsequence of the
  quick view title
- **THEN** `view.quick_toggle` appears in the ranked results
