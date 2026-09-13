## ADDED Requirements

### Requirement: Native desktop proves network browsing and switcher states
The existing instrumented native webview harness SHALL drive N01–N05, N17, N19 and N22 with fixture-backed commands, pointer and keyboard. Acceptance SHALL cover 1280x800 and 1024x768, 25/50/75 percent pane splits, Daylight/Night plus Dark/System state checks, long addresses, stable focus and capability refusals. Captures SHALL follow reviewed references and enumerated corrections and record actual e2e outcomes/platform limits without substituting DOM text for product state.

#### Scenario: Open share through Network
- **WHEN** the user opens the right switcher, browses a server and chooses a fixture share
- **THEN** the right File window contains that share's marker and left tab state is retained

#### Scenario: Incomplete browse remains useful
- **WHEN** fixture enumeration fails after known shares exist
- **THEN** known rows, retry/manual entry and keyboard menus remain reachable in the real webview
