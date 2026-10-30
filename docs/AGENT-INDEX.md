# Agent documentation map (Helm)

Use these tables to **open only** what the task needs. Do **not** load all of `docs/`
into context. Combine one or two scoped docs with the relevant rows.

Paths are relative to the repo root unless noted.

## Start here

| Topic | Path | When to read |
| ----- | ---- | ------------ |
| Agent instructions (canonical) | [../AGENTS.md](../AGENTS.md) | Any agent, any task — behavioral rules, tests, ecosystem impact, git, OpenSpec |
| **User guide** | [user-guide.md](user-guide.md) | End-user daily driver — install/open, panes, file ops, archives, find/view, connections, settings |
| **TC migration** | [tc-migration.md](tc-migration.md) | “Your hands already know Helm” — TC→Helm chord cheat sheet + §7.2 deviations |
| **Running Helm** | [running-helm.md](running-helm.md) | How to build and drive the product today — **Quick start** (desktop + CLI + TUI), every `helm-cli` command, queue semantics, workspace session grammar, and what the desktop and TUI shells do and do not do (agent/developer surface; end users prefer the user guide) |
| Conceptual architecture | [architecture-map.md](architecture-map.md) | High-level structure, layering, how pieces fit |
| Founding architecture | [ARCHITECTURE.md](ARCHITECTURE.md) | Principles P1–P4, budgets, keymap, reliability, roadmap skeleton |
| Repository layout | [monorepo.md](monorepo.md) | Workspace layout, cargo commands, what not to do |
| Tech stack baseline | [tech-stack.md](tech-stack.md) | Locked technology choices; before adding a dependency |
| Decision process (ADRs) | [decisions.md](decisions.md) | Writing, superseding, or linking decisions; after an `openspec archive` |
| ADR index | [adr/README.md](adr/README.md) | Which ADRs exist and their status |
| MVP implementation plan | [MVP-PLAN.md](MVP-PLAN.md) | Phase scope, exit criteria, what’s in/out of MVP |
| V2 plan (GUI excellence) | [V2-PLAN.md](V2-PLAN.md) | Post-MVP release: scope, slices V2-a…d, decision record D1–D13, R9 hardware gate |
| Approved workspace redesign | [../design/workspace-refresh/PLAN.md](../design/workspace-refresh/PLAN.md) · [visual contract](../design/workspace-refresh/VISUAL-CONTRACT.md) · [adr/0099](adr/0099-workspace-refresh-amends-the-identity-palette-and-icon-rules.md) | Settings, panes, shell, settings-menu and keyboard-help archived (orders 0–4b). Operations (order 5) archived; network browser (6) archived 2026-09-13 (ADR-0112); network connections (7) archived 2026-09-14 (ADR-0113, ADR-0114); recovery (8) implemented with native evidence recorded 2026-09-19 (ADR-0115); archived 2026-09-19; measured visual fidelity and preserved product behavior |
| Operations redesign (archived September 9) | [../design/workspace-refresh/OPERATIONS.md](../design/workspace-refresh/OPERATIONS.md) · [OpenSpec proposal](../openspec/changes/archive/2026-09-09-workspace-operations-redesign/proposal.md) · [tasks](../openspec/changes/archive/2026-09-09-workspace-operations-redesign/tasks.md) · [evidence](../design/workspace-refresh/evidence/workspace-operations-redesign/) | Active-first queue/history, idle/single/two/many bands, bounded core/API/CLI transfer detail. Archived and synced; `comparison.md` in evidence was rewritten from the 10.1 recapture (accepted corrections recorded; not pixel goldens). Original approved shell/settings/pane images unchanged |
| Stable-release roadmap | [roadmap.md](roadmap.md) | Current capabilities and large-directory speed, competitor references, release gates G1–G5, candidates R1–R18, and proposed sequencing (not committed scope) |
| Networking plan (shipped baseline) | [networking-plan.md](networking-plan.md) | Shipped discovery/connections slices 1–8 as history, plus the 2026-09-19 restore amendment from workspace-network-recovery |
| Network workspace redesign | [../design/workspace-refresh/NETWORKING.md](../design/workspace-refresh/NETWORKING.md) · [22 mockups](../design/workspace-refresh/NETWORK-MOCKUPS.md) · [delivery plan](../design/workspace-refresh/PLAN.md) | Three complete OpenSpec artifact sets: browser, connections, recovery; orders 6–8 after shell/operations; browser (6) archived 2026-09-13 (Linux native loop green 11 passed / 0 failed, captured 2026-09-13T14:15:52.425Z; goldens N01/N17/N19/N22; N02–N05 and scoped variants diagnostic; Windows/macOS not claimed — see [evidence README](../design/workspace-refresh/evidence/workspace-network-browser/README.md) and [ADR-0112](adr/0112-typed-pane-routes-and-session-v2.md)); connections (7) archived 2026-09-14 (ADR-0113/ADR-0114; Linux native loop green 3 passed / 0 failed, 26 captures at both sizes, no golden accepted — see [evidence README](../design/workspace-refresh/evidence/workspace-network-connections/README.md)); recovery (8) implemented with native evidence recorded 2026-09-19 (Linux WebKitGTK, 4 passed, 18 captures, no golden accepted; N13 not natively captured — see [evidence README](../design/workspace-refresh/evidence/workspace-network-recovery/README.md)); ADR-0115 accepted; archived 2026-09-19; Find (8a) archived 2026-09-30 (ADR-0117, ADR-0118) |
| Network implementation changes | [browser](../openspec/changes/archive/2026-09-13-workspace-network-browser/proposal.md) · [connections](../openspec/changes/archive/2026-09-14-workspace-network-connections/proposal.md) · [recovery](../openspec/changes/archive/2026-09-19-workspace-network-recovery/proposal.md) | Typed routes/bounded catalogue — **archived 2026-09-13 (ADR-0112)**; stable saved IDs/shared attempts/editor — **archived 2026-09-14 (ADR-0113, ADR-0114)**; unavailable remote restore/provider retry and queue integration — **implemented with native evidence 2026-09-19 (ADR-0115); archived 2026-09-19** |
| Desktop Find redesign (archived September 30) | [design](../design/workspace-refresh/FIND.md) · [preview](../design/workspace-refresh/find-preview.html) · [tasks](../openspec/changes/archive/2026-09-30-workspace-find-redesign/tasks.md) · [native evidence](../design/workspace-refresh/evidence/workspace-find-redesign/native-acceptance/README.md) · [user guide](user-guide.md) · [running-helm](running-helm.md) § Find files · [TC deviation (Esc hides)](tc-migration.md) | Order 8a, archived 2026-09-30 (ADR-0117, ADR-0118), appearance accepted with documented limits: tabbed Search/Advanced/Saved dialog, typed criteria, exclusions/multiple roots, result refinement/preview, hide-not-cancel Escape, Close results (`find.close_results`), saved/recent searches, skipped coverage. Native Windows evidence via CDP drives; Playwright find specs are Linux-only; macOS not covered. TUI handoff: [TUI.md](../design/workspace-refresh/TUI.md) § Find capability handoff |
| Favorites navigation (archived October 7) | [design](../design/workspace-refresh/FAVORITES.md) · [storage](favorites-store.md) · [user guide](user-guide.md) · [tasks](../openspec/changes/archive/2026-10-07-workspace-favorites-navigation/tasks.md) · [evidence](../design/workspace-refresh/evidence/workspace-favorites-navigation/) · [ADR-0119](adr/0119-favorites-use-stable-typed-identity-and-serialized-v2-transactions.md) · [ADR-0120](adr/0120-core-owns-bounded-folder-navigation-and-captured-intents.md) | Order 8b completed/synced after Find/network recovery, before TUI: bounded picker, typed v2 targets, transactions/revisions and captured pane modes. Independent review READY; eleven CLI, 78 local and ten remote native checks. Delegated production acceptance; documented timing/platform/cleanup limits. TUI owns terminal presentation |
| Favorites quick access (F2, archived October 30) | [archived change](../openspec/changes/archive/2026-10-30-favorites-quick-access/proposal.md) · [tasks](../openspec/changes/archive/2026-10-30-favorites-quick-access/tasks.md) · [ADR-0125](adr/0125-key-bindings-carry-validated-favorite-arguments.md) · [status](../design/workspace-refresh/PLAN.md#favorites-quick-access-f2) · [visual contract](../design/workspace-refresh/VISUAL-CONTRACT.md#favorites-quick-access-f2--interaction-contract) · [user guide](user-guide.md#favorites--folders-desktop) · [keymap/CLI](running-helm.md#favorite-shortcuts) · [TC migration](tc-migration.md#directory-hotlist-quick-access) · [native coverage](../design/workspace-refresh/evidence/favorites-quick-access/native-coverage.md) · [TUI receipt](../design/workspace-refresh/evidence/favorites-quick-access/tui-native/runs/20261028T233346Z/result.json) · [host audit](../design/workspace-refresh/evidence/favorites-quick-access/host-shortcut-audit.md) | Implemented and natively verified on Windows/Linux desktop and Linux PTY: split body/picker and chevron/menu, saved-folder state, stable-ID workspace shortcuts versus scoped digits. Technical suites and the [formal four-step loop](../design/workspace-refresh/evidence/favorites-quick-access/execution-receipts/final-native-20261028T233404Z/e2e-results.json) are verified. Independent [whole-session technical review](../design/workspace-refresh/evidence/favorites-quick-access/execution-receipts/final-native-20261028T233404Z/whole-session-final-review.md) is complete with no findings. 29/29 tasks; the user accepted the 54-image gallery on 2026-10-30; no F2 canonical goldens. Favorite store remains v2; chords belong in keymap.toml |
| TUI workspace redesign (archived October 11) | [design](../design/workspace-refresh/TUI.md) · [tasks](../openspec/changes/archive/2026-10-11-workspace-tui-redesign/tasks.md) · [ADR-0121](adr/0121-terminal-workspace-is-cell-composition.md) · [e2e record](../design/workspace-refresh/evidence/workspace-tui-redesign/e2e-record-8.3.json) · [visual 8.2](../design/workspace-refresh/evidence/workspace-tui-redesign/visual-8.2.json) · [visual 8.4](../design/workspace-refresh/evidence/workspace-tui-redesign/visual-8.4.json) · [comparison](../design/workspace-refresh/evidence/workspace-tui-redesign/visual-comparison-8.4.md) | Order 9 after Favorites (8b), archived 2026-10-11 (ADR-0121): terminal panes, dialogs, jobs, Find, viewer, quick view, locations, connections, Settings, Help, and Commands |

## Architecture decisions (ADRs)

| Topic | Path | When to read |
| ----- | ---- | ------------ |
| Phase 0 tracer-bullet spine | [adr/0001-tracer-bullet-phase0-spine.md](adr/0001-tracer-bullet-phase0-spine.md) | Why the vertical slice exists |
| Bounded API list window | [adr/0002-bounded-api-list-window.md](adr/0002-bounded-api-list-window.md) | Listing/query payload bounds + snapshot guard |
| Dev fixtures / fake provider | [adr/0003-dev-fixtures-fake-provider.md](adr/0003-dev-fixtures-fake-provider.md) | `dev-fixtures` feature and FakeVfs wiring |

## Core subsystems

| Topic | Path | When to read |
| ----- | ---- | ------------ |
| VFS trait & providers | [ARCHITECTURE.md](ARCHITECTURE.md) §5.2 · [openspec/specs/vfs-provider](../openspec/specs/vfs-provider) | Changing or implementing `VfsProvider` |
| Listing engine | [ARCHITECTURE.md](ARCHITECTURE.md) §5.3 · [openspec/specs/listing-engine](../openspec/specs/listing-engine) | Sort, filter, windowed queries |
| Frontend API | [ARCHITECTURE.md](ARCHITECTURE.md) §6 · [openspec/specs/frontend-api](../openspec/specs/frontend-api) | Commands, queries, events, snapshots |
| Operation engine | [architecture-map.md](architecture-map.md) §5 · [ARCHITECTURE.md](ARCHITECTURE.md) §5.4 · `crates/helm-ops` | The job queue: conflict policies, the journal, why there is no daemon, and how a frontend reaches it |
| Saved connections & attempts | [running-helm.md](running-helm.md) § Saved connections · [core-guide.md](core-guide.md) § Saved connection records and the attempt coordinator · [openspec/specs/connection-manager](../openspec/specs/connection-manager) · [workspace-network-connections change](../openspec/changes/archive/2026-09-14-workspace-network-connections/proposal.md) | Stable opaque record ids, versioned/id-addressed store with atomic migration, one bounded attempt coordinator (typed stages, 32/32/128 caps, cancel vs OS Stop waiting, separate connect/open/save/keychain outcomes), credential consent and host-key evidence |
| Keybindings / TC map | [ARCHITECTURE.md](ARCHITECTURE.md) §7 | Adding commands or changing bindings |
| Performance budgets | [ARCHITECTURE.md](ARCHITECTURE.md) §3 · [benchmarks.md](benchmarks.md) | Before claiming perf work done; adding benches |
| Benchmark calibration | [benchmarks.md](benchmarks.md) | Reference hardware, measured numbers, how to measure honestly, why the CI multiplier exists |
| Soak release gate | [ARCHITECTURE.md](ARCHITECTURE.md) §3 §8.2 · [soak.md](soak.md) · [adr/0008-benchmark-budget-gate-runner-multiplier.md](adr/0008-benchmark-budget-gate-runner-multiplier.md) | Four scenarios (copy-tree, watch-storm, nav-leak, remote-transfer), multiplier discipline, how to run `helm-cli soak` |
| Desktop packaging / release | [packaging.md](packaging.md) · [../.github/workflows/release.yml](../.github/workflows/release.yml) | Local `tauri build`, artifact matrix, optional signing secrets, unsigned caveats, tag → draft Release |
| Using / testing the core | [core-guide.md](core-guide.md) | Driving the listing engine, sort/filter/watch semantics, `helm-cli` commands, `FakeVfs` / scripted watches / test clock / hostile + stress fixtures |
| Find files (Alt+F7) | [running-helm.md](running-helm.md) § Find files · [adr/0041-find-session-virtual-listing.md](adr/0041-find-session-virtual-listing.md) | Recursive name/content find; `FindSession` results window; `helm-cli find` |
| Internal viewer (F3) | [running-helm.md](running-helm.md) § Internal viewer · [adr/0042-streaming-internal-viewer.md](adr/0042-streaming-internal-viewer.md) | Streaming text/hex/image-meta `ViewerSession`; `helm-cli view`; no full-file load |
| Quick view (Ctrl+Q) | [running-helm.md](running-helm.md) § Quick view · [adr/0043-quick-view-overlay-session.md](adr/0043-quick-view-overlay-session.md) | Inactive-pane overlay `ViewerSession`; `view.quick_toggle`; live cursor sync |
| Desktop file tools | [user-guide.md](user-guide.md) · [running-helm.md](running-helm.md) § The workspace session · [adr/0096-desktop-file-tools-keep-enrichment-off-listing.md](adr/0096-desktop-file-tools-keep-enrichment-off-listing.md) | Native file clipboard (Ctrl+C/X/V), OS drag-out and external drops, queued imports, on-demand Properties / Open With, Copy Path / Copy Names, deferred type icons and the Ext column. Linux-verified natively; Windows/macOS compile and are unit-tested only |
| Themed file icons | [user-guide.md](user-guide.md) · [adr/0098-cache-name-derived-themed-icons-off-listing.md](adr/0098-cache-name-derived-themed-icons-off-listing.md) | Cached name-derived system artwork, bundled fallback, independent `ui.icon_size`; no per-file storage work |
| System Properties dialog | [user-guide.md](user-guide.md) · [running-helm.md](running-helm.md) § The workspace session · [adr/0097-properties-delegates-to-the-operating-system.md](adr/0097-properties-delegates-to-the-operating-system.md) | `file.properties` hands the chosen set to the OS's own Properties window (`Query::PropertiesRoute`, `query properties-route <pane>`), falling back whole to Helm's bounded dialog with a stated reason. All-or-nothing routing, 32-item bound, fire-and-forget handoff off the workspace lock. Linux route verified against a real desktop; Windows/macOS compile and are unit-tested only |
| External editor (F4) | [running-helm.md](running-helm.md) § External editor | `file.edit`: attached `tools.editor`, `VISUAL`, `EDITOR`, then `notepad.exe` / `open -e` / `xdg-open`; one-shot CLI starts at `VISUAL`; local OS paths only |
| Testing & reliability | [ARCHITECTURE.md](ARCHITECTURE.md) §8 · [openspec/specs/fake-vfs-harness](../openspec/specs/fake-vfs-harness) · [openspec/specs/ci-reliability](../openspec/specs/ci-reliability) | Harness, gates, regression contract |
| Cargo workspace | [monorepo.md](monorepo.md) · [openspec/specs/cargo-workspace](../openspec/specs/cargo-workspace) | Members, dependency rule |
| CLI (`helm-cli`) | [openspec/specs/helm-cli-ls](../openspec/specs/helm-cli-ls) · `apps/helm-cli/` | Headless product loop |

## Testing & CI

| Topic | Path | When to read |
| ----- | ---- | ------------ |
| How to run tests | [monorepo.md](monorepo.md) §2 · [../AGENTS.md](../AGENTS.md) § Tests | Local narrow vs workspace commands |
| Product-loop policy | [../AGENTS.md](../AGENTS.md) § Product loop | When to drive `helm-cli` / later Playwright |
| CI workflow | [../.github/workflows/ci.yml](../.github/workflows/ci.yml) | Gates, OS matrix, coverage exemptions |
| Mutation testing | [mutation-testing.md](mutation-testing.md) | `cargo-mutants` baseline, survivor triage, why it is not a CI gate yet |

## OpenSpec

Capabilities live under [`../openspec/specs/`](../openspec/specs/) and in-flight changes
under [`../openspec/changes/`](../openspec/changes/). Read **only** the capability the
task touches (plus what it directly consumes). Capabilities are flat, domain-named —
e.g. `vfs-provider`, `listing-engine`, `frontend-api`, `fake-vfs-harness`,
`helm-cli-ls`, `ci-reliability`, `cargo-workspace`. See [../AGENTS.md](../AGENTS.md) §
OpenSpec workflow.

| In flight / recent | Path | When to read |
| ------------------ | ---- | ------------ |
| Archived changes | [../openspec/changes/archive/](../openspec/changes/archive/) | Phase 0 bedrock through Phase 3A-ii operation engine (see `2026-07-30-phase-3a-ii-operation-engine`) |
