## ADDED Requirements

### Requirement: SFTP creates symbolic links and negotiated hard links
`SftpProvider` SHALL implement `create_link` for symbolic links through `SSH_FXP_SYMLINK`, storing the target text exactly as requested. It SHALL use the OpenSSH argument order when the server's SSH banner identifies OpenSSH, and the SFTP draft order otherwise. It SHALL advertise `create_symlink` only after that ordering is verified against a real OpenSSH server. It SHALL create hard links only through the `hardlink@openssh.com` extension, and SHALL advertise `create_hardlink` only for sessions whose server announced that extension. `create_junction` SHALL be false. Remote failures SHALL map to the typed errors already defined for SFTP write operations. Because SFTP exposes no node identity, `create_link` SHALL return no removal guard. `remove_link_guarded` SHALL return `Unsupported`.

#### Scenario: Server without the hard-link extension
- **WHEN** an SFTP session's server does not announce `hardlink@openssh.com`
- **THEN** capabilities for that mount report `create_hardlink: false` and a hard-link request is refused as `Unsupported`

#### Scenario: Remote symbolic link stores the requested text
- **WHEN** a relative symbolic link with target text `../shared/data` is created on an SFTP mount
- **THEN** reading the remote link returns exactly `../shared/data`
