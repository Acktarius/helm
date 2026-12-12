## Why

When a local copy, move, rename, delete, new folder or attribute change is refused by the operating system ("Access denied" / `EACCES`), Helm can only record the failure. The user then has to leave Helm, open an elevated Explorer, terminal or second file manager, and redo exactly the work Helm already planned. Directory Opus prompts through UAC for protected folders, Total Commander offers "As Administrator", Dolphin has `admin://`, and Far Manager elevates individual operations. Helm's only consent path today is the Windows Recycle Bin prompt (ADR-0160, `os-trash`), and the founding document already reserves an elevation port in `helm-platform` (`ARCHITECTURE.md` §5.5).

Elevation is security-critical. Helm must stay an unprivileged program, and nothing it adds may become a way for another program, a planted link or a tampered file to borrow administrator rights. This change therefore adds a narrow, explicit retry of failed work, not an "admin mode".

## What Changes

- **Typed elevation eligibility on failures:** an item failure that the local provider reports as access denied carries an elevation eligibility: eligible, or ineligible with a typed reason (not access denied, remote or archive provider, unsupported operation, no proof that the failed attempt left no partial effect, link or reparse point on the path, multiple hard links, platform unsupported, helper not installed in a protected location, already elevated, no interactive session, disabled by setting, evidence missing from an older journal).
- **Retry with administrator rights:** a user (or script) explicitly asks to retry eligible failures of one job: the current parked failure (new failure decision `retry-elevated`) or, for a finished job, a bounded selection of its eligible recorded failures. Helm first shows the exact actions, then the OS asks for consent. Nothing is ever elevated automatically.
- **One-shot helper process:** a small separate binary, `helm-elevate`, installed next to Helm in an administrator-protected location, is launched once per request through the OS consent mechanism: Windows UAC (`ShellExecuteEx` with `runas`) and Linux polkit (`pkexec` with a dedicated action that always requires authentication). macOS is **deferred**: elevation reports `PlatformUnsupported` there (see design). The helper receives a manifest of exact actions whose BLAKE3 digest is fixed on its command line, re-verifies every path and identity with no-follow, handle-relative operations (TOCTOU), executes only those actions, reports per-item outcomes over an inherited channel, and exits. There is no persistent elevated process.
- **Linked elevated job with audit:** each request runs as its own queue job linked to the origin job. Its history entry records the request digest, the consent outcome (approved, declined, unavailable, expired), and each item's outcome. Declined consent is a typed outcome that changes nothing. Elevated effects are an undo barrier.
- **Setting:** `safety.offer_elevated_retry` (default `true`; UI label "Offer to retry with administrator rights") hides the offer and refuses requests when `false`.
- **CLI (P2):** `helm-cli queue retry-elevated <JOB> [--item N...] [--dry-run] [--expect-digest D] [--json] --queue DIR` and `helm-cli queue resolve-failure <JOB> --decision retry-elevated [--dry-run] [--json]`. The dry run prints the exact manifest and its digest without asking the OS for anything; `--expect-digest` binds the apply to what was reviewed.
- **Frontends:** the desktop and TUI failure cards gain **Retry with administrator rights** (local key **E**) when available; job Details → Issues offers the same for a finished job's eligible failures; a confirmation lists the exact actions before the OS prompt; the queue shows "Waiting for administrator approval" and the typed outcome.

## Capabilities

### New Capabilities

- `elevated-retry`: explicit, consent-gated retry of eligible access-denied local item failures through a one-shot, digest-bound helper process, with TOCTOU and link-redirection refusal, typed consent and item outcomes, audit in queue history, and a CLI dry run.

### Modified Capabilities

- `operation-engine`: elevated retry is a second documented exception to "every operation goes through the VFS" (alongside trash); access-denied item failures carry typed elevation evidence; elevated retries run as linked jobs.
- `queue-ui`: a parked failure may offer "Retry with administrator rights"; finished jobs offer elevated retry of eligible failures; the elevated job's consent state and outcome are shown.
- `queue-persistence`: elevation evidence and elevated attempts are journaled through a format transition; an attempt interrupted by a crash is recovered as an unknown outcome and never relaunched automatically.
- `frontend-api`: the failure decision set gains retry-elevated; additive eligibility, plan, consent-outcome and item-outcome types; a retry-elevated command with dry run and digest binding.
- `fake-vfs-harness`: a scripted fake elevation port with a privileged view of `FakeVfs` for deterministic tests.
- `settings-store`: optional `safety.offer_elevated_retry` boolean.

## Impact

- `crates/helm-platform`: `ElevationPort` trait (availability, launch, channel); Windows UAC and Linux pkexec implementations; helper protection checks; handle-based no-follow executor used by the helper. All `#[cfg(target_os)]` stays here.
- New binary crate `apps/helm-elevate` (thin `main` over `helm_platform::elevation::helper_main`); packaging places it beside the desktop, TUI and CLI executables; the Debian package installs a polkit action file. AppImage and unprotected (per-user or development) locations report `HelperNotProtected`.
- `crates/helm-ops`: failure evidence (typed access-denied kind, provider locality, retry proof, item action); `JobRequest::ElevatedRetry`; parked `RetryElevated` decision; journal format transition; undo barrier.
- `crates/helm-core`: eligibility and manifest construction from durable failure evidence, setting gate, command dispatch.
- `crates/helm-api`: additive types and command; `FailureDecision::RetryElevated` (exhaustive consumers updated); insta snapshot updates.
- `crates/helm-testkit`: `FakeElevationPort` with scripted outcomes and a privileged `FakeVfs` view.
- `apps/helm-cli`, `apps/helm-desktop`, `apps/helm-tui`: commands, cards, Details action, confirmation, consent state.
- Dependencies: no new third-party crates. Uses `blake3`, `rand`, `serde_json`, `libc` and `windows` already in the workspace; adds `windows` features (`Win32_System_Pipes` and any needed file-information features). The new binary and process boundary need an ADR.
- Docs: `docs/user-guide.md`, `docs/running-helm.md`, `docs/tc-migration.md`, `docs/agent-settings-guide.md`, `docs/settings-ux.md` quick check, `docs/packaging.md`, `docs/tech-stack.md`, `docs/roadmap.md`, `docs/adr/`.

## Decision record

[ADR-0193](../../../../docs/adr/0193-elevated-retry-uses-a-one-shot-digest-bound-helper.md) records the one-shot helper, consent and file identity checks.
