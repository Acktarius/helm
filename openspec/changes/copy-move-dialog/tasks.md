## 1. Settle the open questions and protect the safety contract

- [x] 1.1 Read the existing move cleanup, journal and temporary-file semantics and decide, per operation kind and per failure shape, where retry can be offered without double-applying a partial effect; record the answer as the source of truth for task 3.2 and close design open question 3.
- [x] 1.2 Decide the headless spelling of the new decisions for `helm-cli` and whether supplied names and apply-to-all are needed there, closing design open question 4.
- [x] 1.3 Add failing conformance tests that a caller-supplied name is re-checked at write time and never overwrites, extending the existing "no code path bypasses the check" suite rather than starting a parallel one. Verify these guards with the group 2 engine work before proceeding beyond that group.

## 2. Carry supplied names through the engine

- [x] 2.1 Add a caller-supplied name to the conflict decision so that it is unrepresentable alongside apply-to-all and cannot be expressed as a submit-time policy; test both impossibilities at the type level.
- [x] 2.2 Resolve a parked collision using the supplied name through the same write-time collision check as any other destination, parking again when the supplied name is itself occupied; make the task 1.3 tests pass.
- [x] 2.3 Verify the supplied name survives the journal and a parked job that outlives its frontend, and that a supplied name never leaks into a later collision's resolution.

## 3. Make non-conflict failures answerable

- [x] 3.1 Add the ask error policy and park a job on a non-conflict item failure using the existing awaiting-decision state, query surface and recovery journal; test that continue and stop behave exactly as before.
- [x] 3.2 Add the failure decision — retry, skip, skip-all, abort — with retry offered only where task 1.1 established it is safe; test that skip-all binds one job's remainder, that abort reports truthful outcome counts, and that a retried item is never applied twice.
- [x] 3.3 Report per-item which decisions are available, distinguishing unavailable from not-yet-chosen, and test an item that cannot be retried.

## 4. Expose the contracts and prove them headlessly

- [x] 4.1 Add the destination validation query with typed refusal reasons and no side effects; test that repeated validation changes no queue, filesystem or job state.
- [x] 4.2 Add the supplied-name and failure-decision commands to the shared API, regenerate the serialization snapshot and TypeScript bindings, and update every exhaustive consumer in the desktop, CLI and TUI.
- [x] 4.3 Extend the CLI so a headless caller can answer both a parked collision and a parked failure per the task 1.2 decision, with entry-point integration tests asserting real destination bytes and job outcomes.

## 5. Build the transfer request dialog

- [x] 5.1 Add the dialog to the F5/F6 gateway using the existing shell overlay system, pre-filled from the inactive pane, creating no job until confirmed and none at all when abandoned; leave drag-and-drop dispatching directly.
- [x] 5.2 Implement the single-item rename interpretation, always-a-directory behaviour for multiple items, and the visible statement of which interpretation applies before confirmation; test the ambiguous single-file case explicitly.
- [x] 5.3 Show the operation, item count and total size, reporting an unknown total as unknown; wire refusal from the task 4.1 query so an invalid destination keeps the dialog open and editable with its reason shown.
- [x] 5.4 Give the dialog keyboard-only operation, initial focus in the destination field, focus return on dismissal, and coordination with the existing overlay and focus-trap rules.

## 6. Extend the parked-job surfaces

- [x] 6.1 Present both sides of a collision with size and, where reported, modification time, showing an unreportable field as unavailable.
- [x] 6.2 Add the typed-name resolution to the conflict presentation without offering apply-to-all alongside it.
- [x] 6.3 Present a job parked on a failure with the same prominence as a collision — attention count, drawer link, details dialog — offering only the decisions the engine reports as available.
- [x] 6.4 Prove that presenting or dismissing either kind of parked job leaves the workspace usable and the job resolvable.

## 7. Verify the whole path

- [x] 7.1 Run the affected engine, API, CLI and TUI suites plus the frontend tests and build, with scoped Clippy and formatting.
- [x] 7.2 Drive the real desktop harness through a renamed copy, a collision answered with a typed name, and a failure answered with retry and with skip, asserting real destination bytes and job outcomes on the instrumented binary.
- [x] 7.3 Capture the transfer request dialog and both parked-job presentations at the supported viewports in the supported themes, and check them against this change's own design intent.

## 8. Document and finish

- [ ] 8.1 Document the destination path interpretation, the new decisions and their availability rules, and the CLI spellings, in the user guide and core guide.
- [ ] 8.2 Review the complete change, resolve findings, and archive only after the required tests and product loops pass.
