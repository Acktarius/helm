## 1. Platform service

- [ ] 1.1 Add the injectable file-properties platform service with a bounded
      request, an explicit availability answer, a fake for tests, and the
      portable no-support default; prove exact-path preservation for names with
      spaces, `&`, quotes and non-ASCII, the count refusal, and that no
      filesystem read or mutation occurs.

## 2. Platform adapters

- [ ] 2.1 Implement the Linux route over `org.freedesktop.FileManager1.ShowItemProperties`
      using the existing GIO D-Bus client: activatable-name availability check,
      GIO file-URI conversion, a bounded timeout off the UI thread, and typed
      unavailable/failure answers; verify against the real session bus with a
      filename containing a space, `&` and a non-ASCII character.
- [ ] 2.2 Implement the Windows `SHObjectProperties` and macOS Finder Get Info
      routes behind the same service, each reporting real availability (including
      absent macOS automation permission) and moving synchronous native work off
      the UI thread; cover them with unit tests and compilation for both targets,
      and claim no runtime verification.

## 3. Route decision in core

- [ ] 3.1 Decide the Properties route from the existing core-owned
      selection-or-cursor export — system dialog only when every entry has an OS
      path — and expose it additively through the API with the deliberate schema
      snapshot update; prove all-or-nothing routing on a mixed set, the fallback
      reason, and that asking does not open anything.

## 4. Desktop wiring

- [ ] 4.1 Route `file.properties` through the decision: hand off when the system
      route is available, fall back to the existing bounded dialog with a visible
      reason otherwise, keep navigation responsive while the request is in
      flight, and never split one request across both dialogs.

## 5. Headless proof and registry

- [ ] 5.1 Expose the route decision and its reason through `helm-cli` without a
      desktop session, and update the registry title/description for
      `file.properties` with its deliberate snapshot change; keep TUI and CLI
      compiling against the shared contracts.

## 6. Verification and documentation

- [ ] 6.1 Exercise the real CLI and desktop paths, add product-loop e2e steps
      covering both routes and the mixed-set fallback, run applicable
      tests/lints/builds, and record platform evidence and limitations.
- [ ] 6.2 Update user/developer/TC-migration documentation and capability
      references for the changed `file.properties` behaviour, perform independent
      review, fix findings, and archive with the architecture decision and
      coherent commits.
