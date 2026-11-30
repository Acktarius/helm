## 1. Windows file imports

- [x] 1.1 Regression-test exact Windows UNC source routing and keep invalid sources out of the queue.
- [x] 1.2 Route native UNC sources through the existing file import workflow.
- [x] 1.3 On Windows, exercise a real SMB file copy through the CLI and verify source and destination bytes.
- [x] 1.4 Rebuild the Windows desktop executable.

## End-to-end verification

The Windows CLI reproduced the original argument error with both standard and extended UNC paths. After the fix, the same import copied a temporary ZIP from a loopback SMB share into a local folder. Both resulting files matched the original bytes. The desktop clipboard adapter uses this shared import command. The user's SMB server and desktop paste were outside this test.

The release executable linked successfully. Windows held the running release open, so the new binary was copied to `target/release/helm-desktop-smb-fix.exe` and verified as a Windows x64 executable.
