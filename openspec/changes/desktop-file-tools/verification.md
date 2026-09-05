# Verification

## Baseline before production changes

- Base product commit: `17044bd`; planning commit: `7d1b636`.
- Host: VMware (`systemd-detect-virt`), Linux, Node v22.18.0. This is not the benchmark reference machine.
- Built unchanged core/CLI with `CARGO_INCREMENTAL=0 cargo run --release -p helm-cli -- bench --entries 100000 --check`.
- Seven subsequent unchanged-binary runs of `target/release/helm-cli bench --entries 100000 --check`, strict multiplier 1:

| Metric | Minimum (ms) | Median (ms) | Existing strict budget (ms) |
| --- | ---: | ---: | ---: |
| Enumerate | 212.709 | 260.014 | 150 |
| Re-sort | 35.340 | 40.129 | 50 |
| Filter keystroke | 21.227 | 26.408 | 30 |

Enumeration already exceeds the strict reference-hardware budget on this guest. No budget or multiplier was changed. Use same-host before/after comparison and deterministic work guards; do not represent this baseline as a passing release performance gate.

## Implementation and final checks

### Pane details

Implementer recorded failing tests before parser/headers, icon controller, catalog and wiring implementation. The following final command passed 48 tests from the frontend directory:

```sh
npx vitest run src/panel/fileNameParts.test.ts src/panel/fileTypeIcons.test.ts src/panel/fileTypeIconCatalog.test.ts src/panel/sortHeaders.test.ts src/panel/sortHeaders.source.test.ts src/panel/FilePanel.fileDetails.source.test.ts src/panel/FilePanel.responsivePresentation.source.test.ts src/panel/FilePanel.dragDrop.source.test.ts src/panel/FilePanel.orchestration.test.ts src/panel/paneChromeController.test.ts
```

`npx tsc --noEmit`, `npx vite build`, Playwright test discovery, and `git diff --check` passed. Vite emits the deferred icon catalog as a separate 1.23 kB chunk (0.74 kB gzip). Independent reviewer `review_pane_details` approved the full frontend diff and directly checked bounded scheduling, stale/disposal handling, addressed sorting, exact-name selectors and shared CSS tracks. Native rendering and scrollbar/header alignment remain for the final product loop.

Coordinator also ran `CARGO_INCREMENTAL=0 cargo check -p helm-desktop` before core modifications; passed.

### Remaining groups

Pending. Record executed commands, meaningful file side effects, native evidence, and remaining platform limitations here before completing the change.
