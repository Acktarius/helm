## 1. Icon resolution service

- [x] 1.1 Add the injectable file-type icon service: content type derived from a
      filename with no filesystem access, resolution keyed and cached per type
      with a retained-byte bound and eviction, an explicit no-icon answer
      distinct from failure, a real availability check, and a fake for tests;
      prove one lookup serves many files of a type, that a nonexistent or
      unreadable path still resolves, and that directories and extensionless
      names always answer.

## 2. Platform adapters

- [x] 2.1 Implement the Linux adapter over the existing GIO/GTK icon APIs
      (`content_type_guess` from the name only, themed icon lookup, scalable form
      preferred); verify on the real host that distinct types yield visibly
      distinct icons and that an environment with no usable theme reports
      unavailable.
- [x] 2.2 Implement the Windows adapter (`SHGetFileInfo` under
      `SHGFI_USEFILEATTRIBUTES`, so no file is touched) and the macOS adapter
      over the existing AppKit stack, each reporting real availability and moving
      synchronous native work off the UI thread; cover with unit tests and
      compilation for both targets, claiming no runtime verification.

## 3. Pane rendering

- [x] 3.1 Deliver resolved icons into the frontend keyed by type — at most one
      in-flight delivery per distinct type, reused while resident and reloadable after eviction — and render them in place of the
      bundled glyphs, keeping the immediate generic icon, the bounded
      visible-window scheduler, duplicate-type coalescing, stale-delivery
      discarding and unchanged row height; prove with deterministic work-count
      tests that resolution stays independent of directory size, and that a row
      is never left without an icon.

## 4. Icon size setting

- [x] 4.1 Add `ui.icon_size` to the versioned settings store additively within
      schema version 1: bounded documented set, shipped default, typed refusal
      of out-of-set values, headless drivability, and independence from
      `ui.density`; update the API schema snapshot deliberately and keep TUI and
      CLI compiling.
- [x] 4.2 Drive the existing `--row-icon` token from the setting with the icon
      clamped inside the row box, and add the Config UI control beside density
      with an accessible label, keyboard operation, live apply, and a visibly
      refused write; prove compact rows with the largest icons keep row height,
      column alignment and the row-motion and contrast gates green, and that
      changing size does not re-enumerate the directory.

## 5. Architecture decision

- [x] 5.1 Write an ADR amending ADR-0096 on the single narrow point that a
      per-type, cached, name-derived icon-theme lookup off the listing path is
      allowed, recording the evidence that separates it from the per-file storage
      work the original decision refused — and stating explicitly that per-file
      association lookup and thumbnails remain rejected.

## 6. Verification and documentation

- [x] 6.1 Exercise the real desktop path, compare large-directory navigation with
      the recorded baseline without relaxing budgets, add product-loop e2e steps
      covering themed icons, the bundled fallback and the size setting, run
      applicable tests/lints/builds, and record platform evidence and
      limitations.
- [x] 6.2 Update user/developer documentation and capability references for
      themed icons, the icon-size setting, and the honest statement that
      appearance now follows the user's icon theme and differs by platform;
      perform independent review, fix findings, and archive with the architecture
      decision and coherent commits.
