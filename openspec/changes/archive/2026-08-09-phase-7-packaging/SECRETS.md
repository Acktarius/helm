# Optional signing / notarization secrets for helm-desktop release builds.
# Promote this table into docs/packaging.md in task 3.1.
#
# When any of these are absent or empty, release.yml must still succeed and
# produce unsigned (or platform-default unsigned) installers. Do not treat
# empty secrets as a hard failure.

| Secret | Platform | Purpose |
| ------ | -------- | ------- |
| `APPLE_CERTIFICATE` | macOS | Base64-encoded Developer ID Application `.p12` |
| `APPLE_CERTIFICATE_PASSWORD` | macOS | Password for the `.p12` |
| `APPLE_SIGNING_IDENTITY` | macOS | codesign identity string (e.g. `Developer ID Application: …`) |
| `APPLE_ID` | macOS | Apple ID for notarization |
| `APPLE_APP_SPECIFIC_PASSWORD` | macOS | App-specific password for notarization; `release.yml` also maps it to `APPLE_PASSWORD` (what Tauri reads) |
| `APPLE_TEAM_ID` | macOS | Team ID for notarization |
| `WINDOWS_CERTIFICATE` | Windows | Base64-encoded Authenticode PFX/P12 |
| `WINDOWS_CERTIFICATE_PASSWORD` | Windows | Password for the Windows certificate |

## Omit-empty mechanism (required)

GitHub Actions injects an **empty string** for unset secrets when you write
`env: APPLE_CERTIFICATE: ${{ secrets.APPLE_CERTIFICATE }}` on a step. That is
**not** the same as leaving the variable unset. `tauri-apps/tauri-action` treats
a present-but-empty cert as “try to import”, which fails (especially on macOS).
See [tauri-apps/tauri-action#809](https://github.com/tauri-apps/tauri-action/issues/809).

`release.yml` therefore:

1. Runs an **Export optional signing env** step that reads each secret into that
   step’s `env` only.
2. Appends a name to `$GITHUB_ENV` **only when** the value is non-empty
   (`[ -n "$value" ]`), using a heredoc delimiter for multiline-safe values.
3. Keeps `APPLE_*` / `WINDOWS_*` **out** of the tauri-action steps’ `env:`
   blocks (those steps only set `GITHUB_TOKEN` and `APPIMAGELAUNCHER_DISABLE`).
   Signing vars reach tauri-action solely via `GITHUB_ENV` when exported.

If a secret is missing or empty, it is never written to `GITHUB_ENV`, so
tauri-action never sees it and the unsigned path proceeds.

Notes:

- Until these are configured in the GitHub repo/org secrets, draft Releases and
  dispatch dry-runs ship **unsigned** installers (Gatekeeper / SmartScreen
  warnings are expected).
- `GITHUB_TOKEN` is provided by Actions automatically; it is not a signing secret.
