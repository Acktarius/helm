## Context

The TUI already owns several explicit full-screen modes and sends their work
through the in-process frontend API. Ctrl+P resolves to the registered
`palette.open` command, but the TUI currently treats that successful UI-entry
command as an ordinary no-op. The saved-connection core, CLI, desktop manager,
wire query, keychain integration, typed host-key errors, and isolated SFTP
fixture already exist.

This change joins those pieces without moving product rules into the frontend.
It is security-sensitive because a first-time password and host-key decision
cross TUI presentation state, even though no new auth or storage contract is
introduced.

## Goals / Non-Goals

**Goals:**

- Make the shared command catalog usable from Ctrl+P in a terminal.
- Let a TUI user complete the saved-SFTP lifecycle, including first-time
  credentials, TOFU, mismatch refusal, connect-and-open, disconnect, and delete.
- Keep listings, commands, credential storage, and host-key policy authoritative
  in the existing core and platform layers.
- Preserve browsing when connection-store setup or loading fails.
- Prove production input, startup wiring, SFTP side effects, and secret-free
  persistence through the real PTY binary.

**Non-Goals:**

- A generic modal framework, new provider, store-schema change, or API shape.
- Mouse support or changes to the desktop manager.
- Static binary packaging or the final plain-SSH V2-c release gate.

## Decisions

### Explicit full-screen modes

Add `Palette` and `Connections` to the current exclusive input-mode enum. Put
their pure selection, form, prompt, and projection state in focused modules;
keep `App` responsible for queries, dispatch, mode transitions, and drawing.

This matches Search, Viewer, and Jobs and makes nested prompt ownership clear.
A reusable modal framework was rejected because it would create an abstraction
before the terminal surfaces establish a stable common shape. A separate
sub-application was rejected because it would split the live workspace and
make return-to-pane and product-loop behavior harder to trust.

### Query-driven palette and manager

The palette reads `Query::Commands`; the manager reads
`Query::Connections`. Each keeps only one bounded last-good response for error
recovery. A failed refresh marks that response stale and shows the current
typed error rather than blanking it or presenting it as fresh.

Palette execution enters the same TUI-aware paths as a key-resolved command.
Commands that need arguments for which the TUI has no prompt fail visibly.
The frontend does not guess arguments or report false success.

### Existing connection command paths

Save and delete dispatch `connections.save` and `connections.delete`.
Credential-backed connect dispatches `connections.connect`. First-time connect
uses `locations.connect` with the queried endpoint fields and
`store_password: true`. Disconnect and pane opening use
`locations.disconnect` and `locations.open` with the queried location id.

After connect succeeds, the manager refreshes until the connection record is
current, then opens that remote in the active pane. An already-connected row
can open directly. The manager closes only after Open succeeds.

Mirroring the desktop controller in Rust was chosen over sharing TypeScript
code because the two frontends run in different languages. The shared boundary
is the API contract, not frontend controller source.

### Secret lifetime and host-key retries

The visible password draft is cleared immediately after submit. A private
pending-connect value may retain the password only while a typed
`HostKeyUntrusted` prompt awaits accept or abort. Success, mismatch, ordinary
failure, abort, and manager close all clear it. Debug and status projections do
not include the secret.

TOFU and mismatch states are selected only from their structured
`ApiErrorKind` values. Accepting TOFU retries the exact pending path with
`accept_new_host_key: true`. Mismatch never renders an accept action. Parsing
messages was rejected because wording changes could alter a security decision.

### Startup store policy

Resolve and attach the normal `ConnectionStore` during `ShellState::open`,
matching desktop and CLI policy. Add an isolated environment override for tests
using the existing process-wide environment guard. Resolution failure remains a
non-fatal shell diagnostic; malformed TOML is surfaced when the manager queries
it.

For the headless product loop, honor the existing `HELM_FAKE_CREDENTIALS`
fixture switch that the desktop connection acceptance path already uses. This
injects `FakeCredentialStore` at the same workspace boundary while the real
connection commands, SFTP provider, known-hosts checks, and persistence still
run. It avoids depending on a desktop Secret Service in CI without adding a
second fixture contract or faking command success.

### Product proof

Extend the established dependency-free PTY harness shape with an embedded SFTP
fixture, isolated connections and known-hosts files, the existing fake-credential
fixture switch, queue, and settings. Drive Ctrl+P through the visible manager
workflow and assert both the remote listing and the final TOML. A mismatch
branch must prove no input can take an accept route.

This is kept as one release-binary loop because the risk is in the seams. Unit
tests cover edge cases; the PTY loop proves those seams are connected.

## Risks / Trade-offs

- **[Secret retained during TOFU]** → Keep it outside renderable/debug state and
  clear it on every terminal path; add focused lifetime tests.
- **[Palette exposes commands without TUI forms]** → Dispatch through the same
  command path and show the typed argument error. Never synthesize values.
- **[Connection selection moves after refresh]** → Reconcile by nickname and
  clamp only when that nickname no longer exists.
- **[Connect succeeds but pane open fails]** → Refresh to show the connected
  truth, keep the manager open, and show the Open error.
- **[Ambient test paths race]** → Extend the crate's one guarded isolation
  helper instead of adding another module-local environment lock.
- **[Large `app.rs`]** → Keep new pure state/projection logic in the two focused
  modules and make only coordinating changes in `App`.

## Migration Plan

There is no data migration. Existing `connections.toml`, keychain entries, and
known-hosts files keep their current format. Rollback removes the two TUI modes
and startup attachment; saved data remains readable by the CLI and desktop.

## Open Questions

None. The approved brainstorm fixes the entry path, interaction scope, secret
lifetime, host-key behavior, product proof, and deferred release work.
