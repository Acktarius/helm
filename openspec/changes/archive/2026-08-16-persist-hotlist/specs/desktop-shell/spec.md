## ADDED Requirements

### Requirement: The shell attaches the persistent hotlist store
The desktop shell SHALL resolve `HELM_HOTLIST_FILE` as a complete path override or use the core default `data_dir()/hotlist.toml`, then load and attach that store before hotlist commands become available. A missing file SHALL start with an empty hotlist. A resolution or load failure MUST NOT prevent browsing and MUST be retained as a hotlist configuration diagnostic.

#### Scenario: Override selects the complete store path
- **WHEN** `HELM_HOTLIST_FILE` names an isolated file
- **THEN** the shell loads and writes that file rather than the platform default

#### Scenario: Broken store does not stop browsing
- **WHEN** the configured hotlist file cannot be parsed or read
- **THEN** ordinary panes remain usable, the hotlist store is not attached, and the shell retains the actionable reason

## MODIFIED Requirements

### Requirement: Config-load failures are reported to the frontend

The shell SHALL make available to the frontend the reason each of its configuration stores failed to load — queue, settings, session, keymap, and hotlist. A user whose configuration or hotlist file is malformed MUST see an explanation somewhere in the window rather than silent working defaults or an apparently fresh hotlist.

These are shell facts — which file this process resolved and why it failed — so they SHALL be carried on the shell's own bridge surface rather than added to the core API. Forwarding them MUST NOT introduce any decision into the bridge, which forwards and decides nothing.

#### Scenario: A malformed settings file is explained in the window

- **WHEN** the shell starts with an unparseable settings file
- **THEN** the shell opens with working defaults, and the reason — naming the file and the problem — is available to the frontend

#### Scenario: A malformed hotlist is explained in the window

- **WHEN** the shell starts with an unparseable hotlist file
- **THEN** browsing remains available and the reason — naming the hotlist file and the problem — is available to the frontend

#### Scenario: A healthy start reports no reason

- **WHEN** every configuration store loads cleanly
- **THEN** no failure reason is reported for any of them

#### Scenario: The bridge stays a forwarder

- **WHEN** the bridge module is inspected
- **THEN** it forwards these reasons without deriving, formatting or deciding any of them
