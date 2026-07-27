## 1. Write-side contract on the trait

- [x] 1.1 Document normative write-side semantics on `VfsProvider::{write, read, mkdir, delete, rename}`: atomicity, behaviour when the target exists, and which typed error each failure returns — enough to implement a new provider without reading an existing one
- [x] 1.2 State the atomic-publish obligation on the trait (a destination is never observable at its final name until complete and flushed) and record that the mechanism belongs to the provider
- [x] 1.3 Make `Capabilities` flags obligations in doc and in test: a flag reported true means the operation is implemented and honours the contract
- [x] 1.4 Settle and document `rename`-over-existing behaviour explicitly rather than inheriting differing platform defaults

## 2. FakeVfs write side

- [x] 2.1 Split `fake_vfs.rs` (already 910 lines) so the filesystem model, the fixture loader and the fault machinery are separable before adding to any of them
- [x] 2.2 Implement in-memory `mkdir`, `delete` (both `DeleteMode`s) and `rename` with the documented semantics; test each failure mode returns a typed error and never panics
- [x] 2.3 Implement in-memory `write`/`read` as streaming handles, accepting bytes incrementally
- [x] 2.4 Implement atomic publish in the fake: a destination appears only on completion; test that an abandoned write leaves nothing enumerable
- [x] 2.5 Report the implemented set honestly through `Capabilities`

## 3. Fault scheduling

- [x] 3.1 Replace the single `Fault::Error` hook with a schedule keyed by (path, operation kind), keeping the existing `list` behaviour working
- [x] 3.2 Implement fail-after-N-calls; test the first N−1 succeed, the Nth fails, and the schedule reports as consumed
- [x] 3.3 Implement fail-after-N-bytes; test the write accepts exactly N bytes before failing
- [x] 3.4 Implement short write (accept fewer bytes than offered, without an error) and test that a caller ignoring the accepted count is caught
- [x] 3.5 Implement injected latency driven by `TestClock`; test it advances only as the clock is stepped and never waits on wall time
- [x] 3.6 Make faults composable across a sequence — "the second write of the fourth file" — and test that shape directly, since 3A-ii's matrix depends on it
- [x] 3.7 Property-test determinism: the same schedule and operation sequence fire at the identical call and byte offset across many runs

## 4. Crash-simulation substrate

- [x] 4.1 Add abandon-at-a-chosen-point for in-flight writes (after N bytes or N calls)
- [x] 4.2 Add medium inspection so a test can assert exactly what survived, including stray temporaries
- [x] 4.3 Test: abandoning mid-write leaves nothing at the destination; abandoning over an existing file leaves the original intact and complete
- [x] 4.4 Document the scope honestly — abandon-and-inspect, **not** §8.1's checkpoint-level crash-and-restart, which needs the persisted queue from 3A-ii

## 5. Conformance suite

- [x] 5.1 Build the suite parameterised over a provider factory, covering every write-side semantic from the `vfs-write` capability
- [x] 5.2 Register `FakeVfs` and make it pass
- [x] 5.3 Encode the platform-conditional expectations (case-insensitivity, reserved names, path length) as expected differences rather than omitted cases. Rename-over-existing is **not** one of them — group 1 settled it as a uniform refusal for every provider (`VfsProvider::rename`: "Providers on POSIX therefore have work to do"), so the suite declares it *and* separately fails any provider that declares the platform default, rather than letting a declaration excuse the behaviour
- [x] 5.4 Prove the suite discriminates: change one covered semantic in one provider and confirm the suite fails for that provider only

## 6. LocalProvider write side

- [x] 6.1 Implement `mkdir`, `delete` (both modes) and `rename` against a real filesystem
- [x] 6.2 Implement `write`/`read` as streaming handles
- [x] 6.3 Implement atomic publish via a same-filesystem temporary plus rename; test an abandoned write leaves no destination and no enumerable temporary
- [x] 6.4 Test that a failed overwrite leaves the original content fully intact
- [x] 6.5 Report capabilities honestly and register `LocalProvider` with the conformance suite; make it pass
- [x] 6.6 Confirm every real-filesystem test is confined to a temporary directory it owns and removes

## 7. Hostile names and long paths on write

- [x] 7.1 Exercise every write operation against the hostile-filename library, honouring per-OS applicability flags
- [x] 7.2 Test that a hostile name round-trips exactly through write → list → read, or is refused in a way the fixture predicts — never silently altered
- [x] 7.3 Test case-collision behaviour on case-insensitive filesystems matches the documented contract rather than silently overwriting
- [x] 7.4 Test Windows long-path writes, consistent with the existing read-side handling

## 8. helm-cli wiring

- [x] 8.1 Add subcommands to write a file with content, read it back, and create a directory
- [x] 8.2 Add delete (both modes) and rename subcommands
- [x] 8.3 Assert resulting filesystem state in tests — file exists with exactly the expected bytes, deleted path is gone — not that a string was printed
- [x] 8.4 Surface write failures actionably: non-zero exit naming what failed, on which path, why
- [x] 8.5 Expose a `--fail-after-bytes` fault hook on the write subcommand, gated behind `dev-fixtures` so it cannot reach a shipped binary — without it the atomic-publish invariant cannot be proven from a shell, since nothing else can make a real write fail partway
- [x] 8.6 Confirm the `--no-default-features` clippy pass still succeeds with the hook feature-gated

## 9. CI and integrity

- [ ] 9.1 Run the conformance suite against both providers on all three OSes
- [ ] 9.2 Extend the real-filesystem hostile-name job to cover creation, not only listing
- [ ] 9.3 Full workspace suite, clippy `-D warnings`, `cargo fmt --check`; confirm coverage floors hold for `helm-vfs` and `helm-testkit`
- [ ] 9.4 Verify no test writes outside a temporary directory it owns

## 10. Product loop acceptance

- [ ] 10.1 Author `e2e.json` steps driving the write path end-to-end through the release binary: create a directory, write a file, read it back, rename it, refuse a non-recursive delete of a populated directory, then delete recursively and confirm it is gone
- [ ] 10.2 Run `forge e2e run` and confirm green — the change's product-loop gate
