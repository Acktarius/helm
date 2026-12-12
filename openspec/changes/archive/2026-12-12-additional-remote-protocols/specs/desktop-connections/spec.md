## ADDED Requirements

### Requirement: Desktop Connect to Server form supports FTP/FTPS and WebDAV
The unified desktop Connect to Server dialog SHALL recognize `ftp://`, `ftps://`, and `dav://` / `davs://` / `https://` WebDAV addresses and offer protocol selection for SFTP, SMB, FTPS, FTP, and WebDAV, clearly badging unencrypted plain FTP / plain HTTP selections before connecting.

#### Scenario: Address prefix selects FTPS or WebDAV protocol automatically
- **WHEN** a user enters `ftps://files.example.com` or `davs://cloud.example.com/remote.php/dav/files/alice` in Connect to Server
- **THEN** the form selects the matching protocol, populates host/path fields, and keeps the protocol draft intact across edits
