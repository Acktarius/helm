# Themed file icons verification — 2026-09-06

Closeout began with the implementation committed at `d8130e6`, then corrected
Windows image delivery, frontend byte bounds, and folder/extensionless wiring.
No foundation redesign tokens have changed. The sections below distinguish
the original verification from each fix and its newer evidence.
The old spine pointed at absent local `.forge/sessions` files. This durable record
replaces those unavailable evidence references with freshly executed checks.

## Product loop

The new `apps/helm-desktop/frontend/e2e/themed-file-icons.spec.ts` uses the existing
Tauri Playwright harness and a freshly rebuilt release binary with embedded
frontend assets. Real Linux/X11 WebKitGTK renders different, successfully decoded
image data for text and PNG types derived from fixture names. The PNG fixture is
plain text on disk, so the route does not depend on sniffing its contents.

The test then supplies invalid image bytes to the existing `<img>` to exercise
real browser decode failure and checks the bundled SVG appears. It does not
remove host theme files or claim this proves a theme-less desktop; deterministic
platform tests cover unavailable themes and missing type icons separately.

The Settings control is focused explicitly because the harness sends untrusted
keyboard events. Arrow-key handling and Enter are exercised, not the browser's
native Tab default action. Size persistence is checked on disk; compact row
heights and visible row identities remain unchanged. The test asserts 14px before
and exactly 18px after the Large choice in compact density, for decoded imagery
and bundled fallback; a zero-size or unchanged icon cannot pass. This presentation assertion
is complemented by scheduler/work-count unit tests for bounded directory work.

## Scope and limitations

Only Linux/X11 is runtime-verified. Windows and macOS compilation can check
adapter types, not native artwork or runtime behavior. System artwork contrast
is outside Helm's chrome contrast gate. The relative performance baseline is
software-renderer evidence, not the hardware absolute frame-budget gate.
No soak tests ran and no performance budgets were changed.

## Results

- `npm run build`: passed (TypeScript and Vite); fresh release e2e build passed.
- `npm test`: 1586/1587 passed; one pre-existing AST boundary case timed out
  during concurrent compilation. The unchanged `coreCommandBoundary.test.ts`
  passed all 21 cases on its scoped retry. Contrast (65 gated checks), row-motion,
  and icon-clamp scripts passed separately; no timeout or gate was relaxed.
- `cargo test -p helm-platform file_type_icons`: 26 passed, including real
  Mint-Y-Sand icon distinctions and deterministic unavailable-theme coverage.
- `cargo test -p helm-desktop file_type_icons --lib`: 11 passed.
- `cargo test -p helm-core icon_size`: 3 passed.
- `cargo test -p helm-cli --lib icon_size`: 3 passed, exercising settings command
  save/show round trips, independent density, and refused-write file preservation.
- `cargo test -p helm-api`: passed, including schema snapshots.
- `cargo check -p helm-tui`: passed.
- `cargo check -p helm-platform --tests --target x86_64-pc-windows-gnu` and
  `--target x86_64-apple-darwin`: both passed. Portable request/pixel tests run on
  Linux; native target tests were compiled, not executed on those platforms.
- `cargo fmt --check`: passed. `cargo clippy -p helm-platform -p helm-desktop --all-targets -- -D warnings`: passed.
- `npx playwright test -c e2e/playwright.config.ts themed-file-icons.spec.ts`:
  passed (1 test, 11.6s). Initial test-authoring runs incorrectly assumed picker
  order and End handling; final test uses the supported two ArrowDowns from
  Medium through Small to Large. Production code did not change.
- Initial 5,000-entry autorun comparison failed during concurrent compilation:
  frame p95 47ms, idle query p95 120ms (5ms required). No budget changed;
  unloaded retry results are below.
- Unloaded `node apps/helm-desktop/frontend/scripts/check-perf-baseline.mjs
  --report-from-autorun`: **failed after two automatic attempts**. Acceptance
  frame p95 was 47ms versus the recorded 15ms baseline (allowed 18.75ms). No
  idle-query or viewer metric failed in that run. This blocks performance
  closeout; the cause has not been isolated to icon logic versus the rendering
  environment. The committed baseline and its tolerance were not changed.

Native evidence is Linux Mint 22.3 / Cinnamon / X11 `:0`, Mint-Y-Sand icon theme,
1280×800 webview. Default rows are 22px, icons 14px, sort controls 25px;
comfortable rows are 26px, compact rows remain 18px with Large icons clamped.
Diagnostic captures copied to
`design/workspace-refresh/evidence/workspace-visual-foundation/native-before/`
are the unchanged product before foundation work.

Binary SHA-256: `515efa0a5dd2f23cb396deb911b86dcad693e63018adde3de87cc7f1bd2e513b`.
CSS SHA-256: `d120b5d819ded4dd12dc1b2748c8cce6fba11c5c74d6cfecf15c65386179fdf7`.
Main JS SHA-256: `d44b94aa1612bdd43aa20a4b46c204c4f16db1b48c1e6486386bc8690e64a197`.

## Outstanding closeout

Independent review identified existing production blockers below; tasks 6.1 and
6.2 remain incomplete. Do not archive or waive these contracts.
The first closeout found that the 512-entry frontend cache lacked a retained-byte
budget and that repeat delivery after eviction conflicted with the strict
once-per-session requirement. The explicit contract correction and byte-budget
follow-up below resolve these findings; performance closeout remains open.

The first closeout found that Windows adapter output was RGBA8 while desktop
`data_url` accepted only SVG/PNG. This delivery gap is fixed by the PNG encoding
follow-up below. Native Windows runtime behavior remains unverified.

ADR-0098 records the required narrow amendment as **Proposed**, pending the
remaining performance and final product-loop gates. ADR-0096
is not silently superseded by partial implementation. Documentation distinguishes
verified portable encoding from unverified Windows runtime behavior.

Independent reviewer rechecked the scoped fixes read-only: the Windows fallback
wording is accurate and the exact 14px-to-18px image/SVG assertions detect unchanged
or empty icons. Those findings are resolved. The verdict does **not** clear the
cache contract defects or approve archival. `openspec validate themed-file-icons
--strict` and `git diff --check` passed.

## Windows RGBA delivery follow-up — 2026-09-06

The bridge now encodes native RGBA8 pixels with the already locked `png` 0.18.1
crate before making a PNG data URL. Width and height must each be 1–256 pixels
(the platform's existing maximum); checked multiplication and exact byte-length
validation run before encoder allocation. Invalid or failed encoding keeps the
ordinary bundled fallback. Encoding remains inside the existing background
command and introduces no listing or core API changes.

Regression evidence uses the platform fake, not a Windows runtime. A non-square
2×3 fixture carries six distinct RGBA samples, including transparent, partial and
opaque alpha. The test independently decodes the delivered base64 and PNG and
compares dimensions, colour format and every pixel byte. Zero/oversized dimensions,
overflow-shaped dimensions, short and excess pixel buffers produce no image and
no panic. The decoder uses the already locked base64 crate as a test-only edge.

- RED: `cargo test -p helm-desktop windows_rgba --lib` failed with zero delivered
  icons versus one required; malformed-image fallback already passed.
- GREEN: `cargo test -p helm-desktop file_type_icons --lib`: 12 passed.
- `cargo clippy -p helm-desktop --all-targets -- -D warnings`: passed.
- `git diff --check` and targeted rustfmt: passed.

No new package versions, frontend build, native desktop run, or Windows runtime
claim was introduced for this portable encoding fix. The earlier release binary
hash and screenshots describe the pre-fix native Linux run. Cache and performance
closeout gates remain open.

Independent Windows-fix review: **PASS, no findings**. It checked bounds before
allocation, background execution, decoded pixel/alpha regression assertions, and
the explicit absence of Windows runtime proof.

## Frontend retained-byte follow-up — 2026-09-06

The contract now explicitly permits reload after eviction: concurrent requests
share one in-flight delivery and resident types reuse that answer across panes.
Keeping literal once-per-session history would require unbounded memory or
permanently disabling later enrichment. Proposal, design, delta spec, spine and
Proposed ADR-0098 record the correction instead of claiming the old rule passed.

Shared settled results, each pane cache and each visible-art map now use the same
byte-aware LRU policy, independently capped at 2 MiB. Keys and image/path strings
are charged at two bytes per UTF-16 code unit plus 64 bytes per entry. Existing
512/64/200 entry limits separately bound absence records and bookkeeping. Two
mounted panes retain at most 10 MiB of these conservative string-policy charges;
this is not total JS heap or browser-decoded image memory. Returned batch maps
also have a 2 MiB cap. No production debug endpoint was added.

In-flight promises live separately from evictable images, with capacity for two
16-type pane batches. Additional callers wait for capacity; transient pressure
never becomes a remembered no-icon answer. Promise keys are capped at 1024 code
units. Mixed large answers may evict unfilled pane placeholders in the same
batch; each reply rebuilds the small bundled path before admission, so later
small images still enrich normally. Navigation and disposal retain their stale
response guards.

- RED: the shared store did not evict a large old payload, an oversized image
  was returned, and a pane publication charged 7,226,356 bytes against 2,097,152.
- GREEN: six scoped icon/catalog/source test files, 42 tests passed. Fixtures
  vary large and small payloads, assert every published map's charge, revisit
  evicted types, and prove three queued batches plus an overlapping caller use
  exactly three shared requests without losing later enrichment.
- TypeScript and Vite build passed; no CSS tokens changed in this unit.
- Independent cache review: **PASS, no findings**; it checked all three byte
  budgets, pending backpressure, reload after eviction, stale delivery, and tests.

Native final verification remains the coordinator's existing harness run. Browser
memory is not used as a byte-budget oracle: pure policy and real controller
publications provide deterministic checks without exposing internal debug state.
The earlier native screenshots and binary hash predate this change.

## Directory and extensionless wiring follow-up — 2026-09-06

The earlier platform tests proved directory answers, but the actual pane excluded
directories and suffixless files at three points: empty scheduler keys, a bridge
that always chose File kind, and a renderer that rejected directory images. The
closeout note retaining bundled-only directories was a description of this gap;
it contradicted the original standard-folder decision and is now corrected.

Ordinary directories now share a reserved `/directory` key and carry the loaded
`is_dir` flag to the desktop-only request (serde defaults omitted flags to false).
The bridge chooses the corresponding platform kind. Suffixless files and dotfiles
use reserved name keys so README and Makefile are not incorrectly grouped.
Normal extension keys remain unchanged; `/` cannot collide with an extension.
Symlinks still receive bundled link artwork, including directory symlinks. No
per-folder variants, target resolution, extra probes or density changes were added.

- Frontend RED: four regressions failed for excluded kinds/names, colliding empty
  keys, dropped directory flags and renderer exclusion.
- Backend RED: a directory named `missing-unreadable-directory.rs` reached the fake
  as `test/rs` instead of `inode/directory`.
- GREEN: 42 scoped frontend tests and 13 desktop icon tests passed; typed frontend
  build, scoped desktop Clippy and formatting passed.
- Native follow-up: **passed**, 1 test in 11.9s against a freshly rebuilt current
  release. Directory and README images decoded; a real directory symlink retained
  SVG artwork; file image decode failure fell back; exact icon sizing persisted.
  Screenshots and geometry live in `evidence/final-native/`.

The first current release build reused old API artifacts from the isolated
pre-icon worktree's shared target directory and failed with missing IconSizeChoice.
Cleaning only workspace-package release artifacts repaired the cache; no source
contract was changed to accommodate the old build.

Current binary SHA-256 after the Windows, byte-budget and directory fixes:
`811d237978d693061c5c9f361d83fb92d1201e21459289f13ba274671d694579`.
Current main JS SHA-256:
`984334abddf2a5e2b031e74f0508c0861a93966e32ab3e3f41dc66b49d163f07`.
The CSS hash is unchanged. Runtime host remains Linux Mint 22.3 / Cinnamon / X11,
Mint-Y-Sand icon theme, 1280×800. These show working colored native folder icons,
not a claim of canonical blue-folder visual identity for the later redesign.

Final scoped directory review: **PASS, no findings**. The reviewer checked reserved
keys, kind forwarding, real folder rendering, filename preservation, symlink
fallback and coverage. Durable native/headless steps and observed results are in
`e2e.json`; this does not create or synthesize a Forge session.

Current 5,000-entry performance observation: frame p95 **39ms**, idle query p95
**19ms**, idle median 2ms. Acceptance **failed** the existing 5ms idle-query gate
and did not reach the viewer run. The unchanged 15ms frame baseline (18.75ms
allowed) also remains unmet. The coordinator's paired pre-icon observation was
44ms frame / 2ms idle query / 20ms viewer; 39ms does not indicate a frame
regression, but the current 19ms query failure remains an unresolved, separate
finding. No threshold was weakened and no all-gates-passed claim is made.

The first paired wrapper reached its second acceptance run, which threw before
its buffered observations were written. The next wrapper retained the complete
failure in `evidence/current-performance.json`; it is not a successful tuple or
proof of a completed viewer comparison. No further autorun repetitions were made.

## Probe phase synchronization follow-up — 2026-09-06

The writer-clock trace (`startup-query-writer-clock.json`) showed the harness's
own probe write landing inside idle query sampling: the old `touch_for_events`
fired a fixed 2 seconds after process launch, but on this host startup took
longer, so the probe's create/remove watcher events and their listing refreshes
overlapped the 60-query idle measurement. That harness defect, not icon logic,
was the residual idle-query failure after the resident-refresh fix.

The acceptance probe is now phase-synchronized. The frontend calls the new
`begin_acceptance_scroll` command only after its final idle query; the backend
keeps the one-shot probe root from startup, refuses the command in every
non-acceptance mode, accepts no caller path, and cannot be restarted. The
reported event count now covers only invalidations received after the scroll
phase begins, so startup events cannot satisfy event-phase proof. Query and
frame sample counts, offsets, pacing, warm-up and all performance thresholds
are unchanged. The contract delta lives in `specs/shell-acceptance/spec.md`.

- RED/GREEN unit evidence: `cargo test -p helm-desktop acceptance --lib`
  (22 passed, including ordinary-mode refusal and one-shot root tests);
  new `frontend/src/acceptance.test.ts` proves the writer starts only after
  all 60 idle queries and that only later events are counted (2 cases).
- Full frontend suite (`npm test`): passed, including the updated
  `core-command-boundary.inventory.json` entry for the new command.
- `npm run build`, `cargo clippy -p helm-desktop --all-targets -- -D warnings`,
  `cargo fmt --check`: passed.
- Final native paired runs (`evidence/startup-query-phase-fixed-performance.json`,
  binary SHA-256 `7f0636c4989e8838e359db228271b59a8ca0cb5440b97c7c513054a5ddeabae3`):
  acceptance idle query p95 **4ms** and **2ms** against the unchanged 5ms gate,
  with `events_received` 4 in both runs — real watcher events delivered during
  the scroll phase. Viewer scroll p95 18ms in both runs. Frame p95 41/42ms is
  labelled NOT ENFORCED on this software-rasterizer host; the historical frame
  baseline failure isolated in `performance-investigation.md` (pre-icon commit
  fails identically at 44ms) remains a separately recorded pre-existing issue.
  The relative-baseline comparator took two automatic attempts: attempt 1 also
  failed roundtrip p95 (observed 4ms against a recorded 1ms baseline, allowed
  ≤3ms) before attempt 2 passed it at 2ms; both attempts fail only the
  pre-existing frame metric in the final comparison. The absolute 5ms
  idle-query gate passed in every final run, and no baseline was changed.
- Final native product loop (`evidence/startup-query-final-native.json` and
  directory): `npm run test:e2e -- themed-file-icons.spec.ts` passed in 12.1s
  on the same binary; captures cover default and compact settings, comfortable
  density, and large icons.

The idle-query performance closeout is now satisfied by passing native runs.
The pre-existing frame-baseline failure is unchanged by this change and stays
open as its own finding; no baseline or threshold was modified.
