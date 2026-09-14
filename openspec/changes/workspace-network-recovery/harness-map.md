# Harness map — workspace-network-recovery (task 1.3)

Maps each acceptance variant (N13 retry, N14 unavailable, startup summary,
deliberate disconnect, denied folder, missing folder, exhausted/held job) to the
existing harness controls, what they can assert, and what they cannot drive on
this Linux host. Per the desktop-playwright delta, **unavailable OS runtime
coverage is reported explicitly, never counted as passed.**

## Existing controls (verified against the tree)

- **Playwright ↔ real desktop** — `apps/helm-desktop/frontend/e2e/` spawns the
  `--features e2e-testing` binary (`helpers/app.ts: startDesktopWithFixture`)
  with an isolated fixture dir (session/connections/keymap/hotlist/queue) and
  attaches to the real WebKitGTK webview through `/tmp/helm-playwright.sock`.
  Every assertion can read the DOM **and** core state (`Query::Connections`,
  `Query::Locations`, persisted TOML) — the connections slice's pattern.
- **`HELM_UI_AUTORUN=networking` + `HELM_NETWORKING_PLAYWRIGHT=1`** — prepares
  SMB/discovery facts (`FakeSmbNetwork`, `FakeDiscovery`, `FixtureMountOpener`)
  and hands control to Playwright (`networking_autorun.rs:845`). No SFTP
  endpoint in this fixture.
- **`HELM_UI_AUTORUN=connections`** — embeds two real in-process SFTP
  `FixtureServer`s (one "foreign" for host-key mismatch), fake credentials and
  isolated known_hosts — but it **self-drives and exits**
  (`runConnectionsAutorun` → `report_connections_result` → `process::exit`);
  there is no `HELM_CONNECTIONS_PLAYWRIGHT` gate, so Playwright cannot drive a
  window against a live SFTP fixture today.
- **`HELM_FAKE_CREDENTIALS=1`** — in-memory keychain.
- **`helm-vfs` SFTP fixture** — real SSH/SFTP server in-process with
  `FixtureServer::disconnect_clients()` (drops sessions; accept loop stays up).
  Reachable from core/CLI tests; **not** exposed through the desktop bridge.
- **Core/CLI headless loop** — `helm-core` integration tests and
  `apps/helm-cli` drive restore, connect, disconnect, copy and the attempt
  registry without any UI; this is where every variant below can be proven at
  domain level today (or with the held fixtures from task 1.2).

## Variant → harness mapping

| Variant | (a) Harness control / fixture | (b) What it can assert | (c) Cannot drive on this Linux host | (d) Provider scope |
| --- | --- | --- | --- | --- |
| **N13 · SFTP retry** (interrupted connection, bounded retry visible, Stop retrying) | Core/CLI: `FixtureServer.disconnect_clients()` mid-listing/mid-copy (pattern in `crates/helm-vfs/tests/sftp_provider.rs`, `crates/helm-ops/tests/sftp_cross_mount.rs`); the retry *observation* (attempt ID, stage, next retry) lands with group 3. Desktop: **no seam today** — reaching N13 in a Playwright-driven window needs a live SFTP fixture plus a disconnect trigger on the bridge; the connections autorun has both servers but self-drives and exits | Core/CLI: retry ownership, bounded count, typed waiter outcomes, byte-exact destination after resume. Desktop (once a seam exists): reconnecting presentation, retained breadcrumb, sibling pane usable, Stop retrying | N13 **in the Playwright window** — no Playwright-reachable SFTP fixture and no `disconnect_clients` bridge seam. Closing the connections-autorun Playwright gate is new harness work (AGENTS.md: stop and ask first) | **SFTP-only.** SMB has no provider-owned retry; never claim SMB offset resume |
| **N14 · unavailable route** (retries exhausted / unreachable / failed restore; retained destination intent) | Core: the task-1.2 held tests + group-2 Unavailable state. Desktop startup side is drivable **today**: pre-write an isolated `connections.toml` with an `auto_reconnect` SFTP record pointing at a closed local port, `HELM_FAKE_CREDENTIALS=1`, launch — the auto-reconnect failure surfaces | Core: route retains endpoint/relative path/cause, no local fall-through. Desktop: failure reason naming the record, in product language; once group 2/5 land: N14 pane with destination + Connect action | The N14 **pane route** does not exist yet (group 2 lands it); only the startup failure report is drivable before then | SFTP-only for the exhausted-retry framing; the unreachable/locked-out framing applies to SMB mounts too (explicit remount action, no resume claim) |
| **Startup summary** (several saved locations need action → one dismissible count notice) | Playwright, today-shaped fixture: isolated `connections.toml` with **several** failing `auto_reconnect` records (mix: closed port = unreachable; record without keychain entry = missing credentials via `HELM_FAKE_CREDENTIALS=1` with nothing seeded) | One count-based notice (not a modal storm, not one red line per failure), dismiss hides only the summary, per-record reasons remain in Saved connections / Settings General diagnostics | Nothing structural — this variant is fully drivable headless on Linux once group 5 lands it; reduced-motion behavior of the notice is not expressible in this WebKitGTK session (pinned by headless tests, as the connections slice recorded) | Provider-agnostic; SMB entries fail via the short silent wait without a credential dialog |
| **Deliberate disconnect** (tab retains destination intent; stays disconnected until explicit connect) | Core/CLI: `Workspace::disconnect_location` (held test 3 from task 1.2). Desktop: SMB disconnect is drivable via the networking fixture's `FakeSmbNetwork`; **SFTP** disconnect with an open tab needs the live-SFTP Playwright seam above | Core: intent retained, no immediate reconnect, Forget preserved. Desktop (SMB, today): disconnect confirm and removal; (SFTP, once seam + group 2 land): Unavailable tab with Connect action | SFTP deliberate-disconnect **pane state** in a Playwright window (same seam gap as N13); OS-level SMB unmount confirmation semantics beyond `FakeSmbNetwork` | SMB disconnect is real through the fake; SFTP disconnect is core/CLI-only until the seam exists |
| **Denied folder** (access denied → parent/location action, no auth retry loop) | Core/CLI: the fixture server serves a real tempdir tree, so a `chmod 000` child dir yields a real permission failure through the SFTP protocol; restore/attempt folder probes (`probe_attempt_folder`) already type it. Desktop: needs the live-SFTP seam | Denied reason is a folder failure (never an offline endpoint), offered action targets a valid parent/location, no auth retry loop starts | The denied-folder **presentation** in a Playwright window (same seam gap). `chmod` semantics are Unix-only — no Windows ACL claim | SFTP-drivable via fixture permissions; SMB "denied" would need OS-level refusal — **report as uncovered by runtime** on this host |
| **Missing folder** (saved remote path no longer exists → location action, no silent redirect) | Core/CLI: saved session route naming a path absent from the fixture tree; restore resolves the endpoint, the folder open fails. Desktop: needs the live-SFTP seam | Destination intent retained, typed missing-folder outcome, offered action opens a valid parent or the location root | Missing-folder **presentation** in a Playwright window (same seam gap) | SFTP-drivable; SMB missing-share/folder is covered only through `FakeSmbNetwork`/listing absence |
| **Exhausted / held job** (job waiting on provider retry; terminal job stays terminal after reconnect) | Core/CLI: `crates/helm-ops/tests/sftp_cross_mount.rs::local_to_sftp_mid_copy_disconnect_settles_with_matching_bytes` pattern — disconnect lands mid-item (`0 < bytes_done < total`), job settles with exact bytes. Desktop: **no job-hold seam** (recorded as a native limit by the connections slice for N16) | Core/CLI: observation links the provider attempt ID, Waiting only while truly suspended, failed jobs stay failed after reconnect, no fabricated throughput. Desktop (once a job-hold seam exists): N13-consistent queue/details with location link and Stop-vs-Cancel scope | Any **Playwright-driven** job-waiting presentation — the desktop harness cannot hold a job mid-transfer today; this is the same recorded gap as N16's busy disconnect | **SFTP-only** for retry-linked Waiting. SMB interrupted copy shows its actual failed/attention outcome with explicit remount — never a resume promise |

## Standing platform limits (this host; inherited from the connections run)

- **Linux WebKitGTK only** — Windows/macOS runtime is not claimed: no host or
  VM exists, so the OS-owned SMB sign-in dialog, GVfs vs. mapped-drive vs.
  `mount_smbfs` behavior and platform disconnect capabilities are untested at
  runtime.
- **No real network** — every fixture is in-process/local (`FixtureServer`,
  `FakeSmbNetwork`, `FakeDiscovery`, `FixtureMountOpener`); no LAN host is
  contacted.
- **`devicePixelRatio` = 1.0** here — high-DPI rendering is unmeasured; record
  the actual value from `captures.json`.
- **Reduced motion** is not expressible in this WebKitGTK session; pin motion
  rules with headless tests instead.
- **Viewport resizing** goes through `wmctrl`/the window manager; a refused
  size must record `reachedViewport: false`, never pretend.
- **`FixtureMountOpener`/`FakeOpener` have no held variant**, so SMB
  `awaiting_os` staging is not observable natively (recorded by the connections
  slice for N11; still true).

## The one structural harness gap

Every "cannot drive in the Playwright window" row above has the same root
cause: the desktop owns a complete live-SFTP fixture
(`apps/helm-desktop/src/connections_autorun.rs`) but binds it to an in-binary
self-driver with no Playwright gate. Adding a `HELM_CONNECTIONS_PLAYWRIGHT`
gate (or an equivalent split) — plus a bridge-visible `disconnect_clients`
trigger and a job-hold seam — is **new harness infrastructure**, which per
AGENTS.md is identified as its own project rather than faked: the implementing
groups should surface it to the user with a rough cost before accepting
reduced native coverage for N13/N14, denied/missing folder and job-state
variants.
