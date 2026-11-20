## ADDED Requirements

### Requirement: The connect form offers the sign-in method
For an SFTP address the desktop connect form and the TUI connect dialog SHALL offer Password, Key file and Agent. Key file SHALL ask for the path; Agent SHALL ask for nothing more. The choice travels with the connect and with the saved shortcut. A credentials-required result for a key connect SHALL ask for the key's passphrase, not a password.

#### Scenario: Agent sign-in asks for no secret
- **WHEN** the user chooses Agent and connects
- **THEN** the begin carries `auth = agent` and no password, and no storage consent
