## ADDED Requirements

### Requirement: The shell attaches a user keymap store

The desktop shell SHALL attach a user keymap store to its workspace at startup, resolved from the
same path policy it already uses to compose the keymap. Without it the rebind, unbind and reset
commands answer a typed "no store configured" refusal, so the Config UI's keymap editor cannot
function.

#### Scenario: A rebind from the desktop reaches the file

- **WHEN** a chord is rebound through the desktop shell
- **THEN** the override is written to the user keymap file the shell resolved, and the chord
  resolves to the new command afterwards

#### Scenario: The store honours the shell's path override

- **WHEN** the shell's keymap path override is set
- **THEN** the attached store uses that path, not the platform default

### Requirement: Config-load failures are reported to the frontend

The shell SHALL make available to the frontend the reason each of its configuration stores failed
to load — queue, settings, session, and keymap. Today only the queue reason reaches the frontend,
so a user whose settings or keymap file is malformed sees working defaults with no explanation
anywhere in the window.

These are shell facts — which file this process resolved and why it failed — so they SHALL be
carried on the shell's own bridge surface rather than added to the core API. Forwarding them MUST
NOT introduce any decision into the bridge, which forwards and decides nothing.

#### Scenario: A malformed settings file is explained in the window

- **WHEN** the shell starts with an unparseable settings file
- **THEN** the shell opens with working defaults, and the reason — naming the file and the problem
  — is available to the frontend

#### Scenario: A healthy start reports no reason

- **WHEN** every configuration store loads cleanly
- **THEN** no failure reason is reported for any of them

#### Scenario: The bridge stays a forwarder

- **WHEN** the bridge module is inspected
- **THEN** it forwards these reasons without deriving, formatting or deciding any of them
