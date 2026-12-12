## 1. Decision record and dependency check

- [x] 1.1 Write the next free ADR, "Elevated retry uses a one-shot, digest-bound helper", covering Decisions 1–12 and the threat model from `design.md`, and add it to `docs/adr/README.md`; record in `docs/tech-stack.md` that no third-party crate is added (reuses `blake3`, `rand`, `serde_json`, `libc`, `windows`), list the new `windows` features and the new `apps/helm-elevate` workspace member; verify the ADR links resolve and `cargo tree -p helm-platform` shows no new third-party crates.

## 2. Platform elevation port and helper

- [x] 2.1 Add `helm_platform::elevation`: manifest types with closed action kinds, bounds (4,096 actions, 1 MiB), stable BLAKE3 review digest and separate BLAKE3 launch digest over the unchanged review record plus launch fields, nonce, deadline and requesting-user identity; framed channel messages (≤ 4 KiB outcome frames, coalesced progress, cancel/pause control); `ElevationPort` trait (availability, launch, channel). Verify with unit and property tests for manifest round-trip, digest stability and bound refusals (`cargo test -p helm-platform`).
- [x] 2.2 Implement the handle-based executor used by the helper: no-follow resolution from the volume root (Linux `openat2` with per-component `O_NOFOLLOW` fallback; Windows `FILE_FLAG_OPEN_REPARSE_POINT` per component plus `GetFinalPathNameByHandleW`), fingerprint re-checks, parent-relative mutations, no-replace and replace-exact publish, staged copies, the hard-link refusal and Linux parent-owner assignment. Verify unprivileged on real temp directories: link swapped into the path, junction/mount point on Windows, modified source, unexpected destination, hard-linked target, staging left nothing after an injected abort; every `unsafe` block has a `SAFETY:` comment and Miri-runnable tests where applicable.
- [x] 2.3 Implement `helper_main` (digest, deadline, nonce, user and Windows pipe-server checks; System32-only DLL search; no environment or working-directory use; exit after one manifest) and the thin `apps/helm-elevate` binary. Verify with tests that feed a tampered, expired, replayed and wrong-user manifest and assert no action runs.
- [x] 2.4 Implement the Windows port (`ShellExecuteExW` `runas`, first-instance named pipe, `ERROR_CANCELLED` → `ConsentDeclined`, already-elevated detection) and the Linux port (`pkexec` with stdio channel, missing agent → `ConsentUnavailable`, uid 0 detection); report `PlatformUnsupported` on macOS; implement the protected-location check (`HelperNotProtected`, `HelperMissing`) with the debug-only `dev-elevation` feature. Verify with unit tests for the location check on crafted ACLs/modes and `cargo clippy -p helm-platform --all-targets -- -D warnings` on Windows; Linux compilation through CI.

## 3. Fake elevation port

- [x] 3.1 Add `FakeElevationPort` and the privileged `FakeVfs` view to `helm-testkit` with scripted availability, consent, per-action behavior, crash-after-N, manifest recording and stepped-clock deadlines. Verify with `cargo test -p helm-testkit` covering every scenario in the `fake-vfs-harness` delta.

## 4. Engine, persistence and core

- [x] 4.1 Record elevation evidence on item failures (typed kind, provider locality, operation/stage, retry proof, reconstructable action, conflict decision) in `helm-ops`, with the journal format transition and `EvidenceUnavailable` for older journals. Verify with `cargo test -p helm-ops`: evidence from a Move whose source removal failed, text-only "denied" not classified, older-journal recovery unchanged, older reader refuses the new format.
- [x] 4.2 Add `JobRequest::ElevatedRetry` (linked origin, awaiting-approval phase, cancel during prompt, pause by control frame, undo barrier) and the parked `RetryElevated` decision (origin stays parked, re-parks with a new generation on any non-`Done` outcome). Verify with `FakeVfs` + `FakeElevationPort` tests for approve, decline, unavailable, helper refusal, `StillDenied`, partial success, cancel during prompt, and the unchanged finished origin.
- [x] 4.3 Add crash recovery for elevated jobs (kept outcomes, remaining `Unknown`, never relaunched, excluded from `ResumeRecovered`) to the crash-simulation suite. Verify by killing the engine at each elevated checkpoint and asserting no helper launch on restart and no repeated action on a new request.
- [x] 4.4 Compute eligibility and build manifests in `helm-core` from journaled evidence only (bounded windows, no listing-path work, ≤ 4,096 actions per request, split count), gate on `safety.offer_elevated_retry`, and dispatch the new command. Verify with `cargo test -p helm-core`, including a test that counts listing-path provider calls before and after a failure query and finds no increase.

## 5. API and settings

- [x] 5.1 Add the additive `helm-api` types (eligibility and reasons, plan, consent and item outcomes, `FailureDecisions.retry_elevated`, retry-elevated command with dry run and expected digest), `FailureDecision::RetryElevated`, and update every exhaustive consumer. Verify with `cargo test -p helm-api` and a deliberate `cargo insta review` of the schema snapshot.
- [x] 5.2 Add `safety.offer_elevated_retry` to the settings store, the checked settings example, `helm-cli settings` and the desktop and TUI Settings (label "Offer to retry with administrator rights" with its explanation sentence, Reset to default, searchable by label, synonyms "admin", "elevate", "UAC", "sudo" and id) following `docs/settings-ux.md`. Verify the settings-store scenarios with `cargo test -p helm-core` and `cargo test -p helm-cli`.

## 6. CLI, desktop and TUI

- [x] 6.1 Add `helm-cli queue retry-elevated` and `queue resolve-failure --decision retry-elevated` with `--dry-run`, `--expect-digest`, `--item` and `--json`, waiting for the elevated job and exiting non-zero unless every action is `Done`; add a `dev-fixtures`-gated access-denied fault flag and fake elevation selection (never in shipped binaries). Verify with `cargo test -p helm-cli` integration tests and snapshot-tested JSON.
- [x] 6.2 Desktop: regenerate API types; add the failure-card button with local key **E**, the Details → Issues action, the exact-action confirmation (escaped names, 128-row window with total), the waiting-for-approval state, outcomes, plain-word unavailable reasons and the Settings entry. Verify with Vitest, the contrast and row-motion gates, and `vite build`.
- [x] 6.3 TUI: add the same offer, key **E**, confirmation, waiting state, outcomes and Settings entry. Verify with `cargo test -p helm-tui`.

## 7. Packaging

- [x] 7.1 Ship `helm-elevate` beside the desktop, TUI and CLI executables in the MSI (per-machine) and Debian packages, install the polkit action `org.helm.elevated-retry` (`auth_admin`, no keep) with the Debian package, and document AppImage, portable and macOS as unavailable in `docs/packaging.md`. Verify by inspecting built MSI and `.deb` contents for the helper path, ownership and policy file.

## 8. Product loop and native evidence

- [x] 8.1 Headless e2e via `helm-cli` (dev-fixtures): copy into a folder with an injected access-denied fault → job `CompletedWithErrors` with an `Eligible` failure → `queue retry-elevated --dry-run --json` returns the action and digest with no side effect → apply with `--expect-digest` under the fake port's approve → the file exists at the destination with the expected bytes, the linked job and history record `Approved` and `Done`, undo reports Unavailable. Repeat for decline (no file change, `ConsentDeclined`, exit non-zero) and for a parked failure under `--on-error ask`. Record the outcome in the change evidence.
- [x] 8.2 Native consent checks (manual; OS consent cannot be automated here): on Windows 10 with the installed MSI, retry a copy into a folder under `Program Files` and a delete of a protected file, approving once and declining once; on Linux with the Debian package and a polkit agent, do the same in a root-owned folder, and confirm no agent over SSH reports `ConsentUnavailable`. Capture the typed outcomes and file state. If automated consent infrastructure (for example a disposable VM with a polkit rule) is wanted, stop and ask the user before building it. macOS is not claimed.

## 9. Documentation

- [x] 9.1 Update `docs/user-guide.md` (when Helm is not allowed to change a file: what is eligible, the two consents, outcomes, undo barrier, platform limits including UAC disabled, unsigned publisher and administrators still being refused), `docs/running-helm.md` (queue command rows, JSON, dry run, digest binding, exit codes, settings field row), `docs/tc-migration.md` ("As Administrator" → retry with administrator rights, documented deviation: Helm never runs elevated as a whole), `docs/agent-settings-guide.md` (field, common request "retry with admin rights" with the rule to show the dry run and ask first), the `docs/settings-ux.md` quick check, and `docs/roadmap.md`. Verify links, then run `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings` and the non-soak workspace tests (`cargo test --workspace --exclude helm-cli`, then `cargo test -p helm-cli --lib` plus the affected CLI integration targets).

## Closure decision

On 2026-12-12 the owner closed tasks 7.1 and 8.2 and accepted the remaining native checks as follow-up work. See [verification](verification.md) for what was tested and what remains unverified.
