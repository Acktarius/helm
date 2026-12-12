# Elevated retry verification

## Headless product loop

Passed on Windows on 2026-12-12 with `cargo test -p helm-cli --jobs 2 --features dev-fixtures --test integration elevated_retry:: -- --test-threads=2`. Each scenario runs the CLI in a fresh directory and reopens its persistent queue across commands. The development flags inject an access denial before writing and simulate consent. The fixture runs the file operation without administrator rights on the native filesystem.

| Scenario | Observed result |
| --- | --- |
| Approve | Copy finished with errors. Its failure was eligible. The review showed one copy and one prompt and left the target absent. Applying the digest wrote the expected bytes. Job 2 linked to job 1 with Approved and Done in history. Undo reported the administrator barrier. |
| Decline | Review left the destination absent. Apply returned a failure exit status. History recorded ConsentDeclined and NotAttempted. The destination stayed absent. |
| Parked | Copy stopped at AwaitingDecision. The reviewed resolution wrote the expected bytes and recorded the linked Approved and Done result. |

## Windows package inspection

Built the x64 debug MSI on 2026-12-12 with Tauri and WiX. The build used the MSI release configuration with debug sidecar paths, the existing production frontend build and a CLI, TUI and helper built with `--no-default-features`. The CLI help exposed the review and digest options and omitted the simulated consent and access-denial switches.

The Windows Installer database for `Helm_2.4.0_x64_en-US.msi` reported `ALLUSERS=1`. Its File and Component tables placed `helm-desktop.exe`, `helm-elevate.exe`, `helm-cli.exe` and `helm-tui.exe` together in `INSTALLDIR`. The generated WiX source placed that directory under 64-bit Program Files by default. This check did not install the package or exercise UAC.

## Native checks outstanding

The package configuration tests cover the Debian paths, policy and release workflow. The release artifacts, installed permissions and operating system prompts still need verification.

- Windows 10, installed per-machine MSI. Check the helper’s location and permissions. Approve and decline retries of a copy and a deletion under Program Files. Record the consent, item results and file state.
- Linux, installed Debian package. Verify the root-owned binaries and policy. Repeat the copy and deletion in a root-owned folder under a polkit agent. Check ConsentUnavailable without an agent over SSH. Verify that a new file can be copied into a writable folder while unsafe removal and rename leave the source intact.
