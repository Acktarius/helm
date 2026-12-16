## Context

See [proposal.md](proposal.md). The desktop renders the original location editor inside `ManagedFoldersSettings.tsx`. Opening Advanced hides `DeveloperStorage.tsx`. Editing a drive starts with its first folder. This explains why two drive rows, five folders and a single legacy location look like conflicting counts.

In `managed/protection`, a check holds a run lock through discovery and may visit 500,000 entries before publishing a sample. An incomplete walk clears the last successful check. A competing startup check can write a failure even while the worker is healthy. A larger walk limit would increase this delay.

## Goals / Non-Goals

- A developer can see which drive needs attention, where future files go and which tools participate without opening a second settings system.
- Keep the main panel usable from a keyboard while discovery, review or cleanup runs. Make monitoring useful even when no tools are detected or no output can be redirected.
- Preserve offline, local operation. No global interception of process launches, project edits, new deletion heuristics, background daemon or guarantee that arbitrary writers cannot fill a disk.

## Decisions

### 1. One Settings surface with two states

Use Helm's Settings sidebar, type scale, spacing, focus ring, theme roles and footer. The drive letter or mount name anchors each row. Align the free and goal columns with tabular figures and consistent binary units. Keep the existing dense file-manager rhythm with thin dividers and a single primary action. Repeating panels, decorative gauges and a stack of nested dialogs would make the critical numbers harder to compare.

**Setup** opens directly on the choices. Suggest existing monitored folders and the existing developer home when unambiguous. On a new machine suggest local project folders with evidence and a goal appropriate to each volume. Leave automation off until confirmation. With no suggestions, offer **Choose projects folder**. Example draft with organization selected, before approval:

```text
Developer Storage
Keep space free and organize new developer files.

Drive             Free         Keep free       Folders
S:                22 GiB       [15] GiB        4 folders ›
C:                26 GiB       [15] GiB        1 folder  ›
                                               Add folder…

[x] Organize new files from supported tools
    S:\tmp\managed-data                         Choose…

Detected tools                     4 of 4 selected    [x] All
[x] Cargo                          Separate build per worktree
[x] Jest                           Tests started through Helm
[x] npm                            Existing cache unchanged
[x] Vitest                         Monitor only

[ ] Clean up automatically when space runs low
    Deletes verified disposable files permanently.

Checks every 5 minutes while signed in.       [Review setup]
```

All examples use illustrative data. Show the real detection results, capabilities and platform schedule. The full checklist is open on first use. Put plain tool names first and one meaningful effect per row. Reveal the evidence, path and reason on request. **All** has checked, mixed and unchecked states and operates on the detected list. Zero selected keeps drive checks available. A late discovery cannot shift keyboard focus or silently change an open review.

**Review setup** replaces the editor body in place. Summarize the schedule, exact folders by drive, excluded tools, proposed writes with old and new paths, and permanent categories independently. Offer **Back** and one explicit **Enable monitoring** or **Enable automatic cleanup**. Keep the draft and scroll position on return. Closing a draft never applies it.

**Returning visit** prioritizes current space. The following example shows an unfinished inventory with valid drive readings.

```text
Developer Storage                              Monitoring on
Space checked 2 min ago · Scanning folders

Drive             Free            Goal          Monitored
S:                22 GiB          15 GiB        4 folders ›
C:                26 GiB          15 GiB        1 folder  ›

Developer files   S:\tmp\managed-data             Change…
Tools             Cargo, Jest, npm, Vitest       Edit tools
Cleanup           Automatic                     Change…

[Free space now]     View activity                Turn off…
```

- **Edit tools** or activating the names expands the same checklist in one step. Show selected names in stable order, with “+5 more” for overflow and an accessible full count. Show excluded or missing tools in the editor. A newly recognized tool appears with “Monitoring only” and a review action if another capability is available. Avoid a popup per tool.
- A drive opens its goal and **all** watched folders. Add, remove and protect folders there. Allow a per-drive change without resetting another drive or global permissions. Keep a full path copyable and keyboard accessible even when visually shortened. Preserve settings search aliases and a clear way back.
- Keep **Free space now** as a preview. Show eligible bytes separately from unknown, skipped and protected items. Explain no undo at the decision point. **View activity** shows last measured recovery, work in progress, gaps, held jobs and actionable failures with timestamps. Avoid speculative weekly totals. Show legacy migration only where old settings exist.
- When a drive is short, promote a specific line such as “S: needs 3 GiB more to reach its goal” next to its action. Show “Checking space…” for a pending first reading and “Scanning folders” independently. Use “Some folders couldn't be checked” with **View folders** for inaccessible areas. Reserve **Repair schedule** for a verified scheduling fault. Avoid repeating warnings and raw worker errors in the main view.
- At the existing 1060 × 800 maximum overlay and at 1280 × 720, keep the heading, goals and main action easy to reach. At narrower widths or 200% zoom stack labels and controls in reading order. Use one scrolling body with visible actions, no horizontal scroll or clipped focus. Preserve readable spacing and contrast in dark, light and high-contrast themes. Use text alongside color, visible keyboard focus distinct from checked state, accessible names with drive or tool, and polite announcements only for meaningful changes. Tab follows the visual order, Space toggles a checkbox, Enter activates the focused action, Escape goes back without applying. Restore focus to the invoker. Match the same sequence in TUI using its established bindings.

### 2. Separate detection, selection and authority

Extend the shared Rust tool catalog for Cargo, sccache, Go, Gradle, npm, pnpm, pip, uv, Jest, Vitest and Playwright. Check standard local install evidence and installed packages in approved workspaces using bounded read-only probes. A dependency declaration, old cache or bundled profile alone is insufficient. Deduplicate versions by stable tool ID, retain relevant installation scopes, and never execute a discovered binary, source a profile or run project code. Distinguish unreliable detection from a confirmed absence.

Store monitoring exclusions by stable ID on this machine. A positive allowlist would miss new installs. Keep previously excluded IDs through uninstall and reinstall. An explicit scope and a selected tool permit observation. A separate reviewed grant binds routing or deletion to the relevant tool, locations, categories and policy revision. New tools inherit observation only. Unknown or mixed producers stay review-only. Keep supervised Helm session permissions distinct. Excluding a tool revokes future tool work at the next safe boundary, invalidates previews and offers separate restoration of owned redirects. Never rewrite a pre-existing path just because a checkbox changed.

Use typed API results for detection evidence, effective capabilities, proposals, grants and reasons. Extend `helm-cli managed protect` with tool listing, selection and organization preview/apply, plus JSON, shared validation and revision-bound confirmation. Report partial discovery without resetting the saved checklist. Keep read-only clients and older reports usable with safe defaults.

### 3. Direct future writes at the producer

Use the approved home for new paths. Reuse an existing compatible location and its recorded mappings, including existing cache paths. Prefer a single reviewed plan of safe defaults over individual per-tool configuration screens.

| Output | Proposed destination | Mechanism |
| --- | --- | --- |
| Stable cache | `cache/<tool>` | Reviewed, supported user-level setting with ownership and restoration record |
| Cargo build | `builds/cargo/<worktree-key>` | Canonical worktree identity, child environment only |
| Test or agent scratch | `temp/<tool-or-agent>/<session>` | Supervised child with private temp variables and completion record |
| Project-bound or unsupported | Existing path | Monitor approved folders and explain the limitation |

Extend the existing supervised CLI launch path with a tool identifier and a side-effect-free JSON preview of resolved paths. Reuse it for participating Helm launches and agent guidance, preserving argv, exit status, job reservations and session finalization. A test command that sets its own temp path can still override the launcher. Inspect only recognized, bounded instruction and script inputs inside approved folders. Report literal overrides such as `S:\jest-tmp` or `S:\cargo-tgt` with source location and a copyable launch suggestion. Do not copy entire command lines or secrets into reports. Update Helm's own agent guidance at implementation time. Leave external repositories untouched.

Never call blanket legacy wiring repair. Validate destination identity, access, available volume and ownership before applying. Record prior state before writes. Roll back only still-owned changes on a failed plan, reporting any unresolved conflict and restart needs. A missing home suspends affected routing and offers **Choose folder**. Protection remains independent. No global temp changes, junctions, automatic project edits or retroactive moves.

### 4. Publish small drive checks first

Preserve the verified five-minute user schedule and startup/job checks. Capture free bytes, committed growth, projected shortfall and a timestamp per physical volume before any tree work. Keep admission serialized with a fresh measurement. Merge updates under a short writer lock keyed by policy revision and observation time. Persist inventory progress and operation errors separately so an old worker cannot overwrite a newer sample or hide a real failure.

Coalesce concurrent sampling and let one worker own discovery or cleanup at a time. Return current activity on contention. Bound each inventory slice by entries, filesystem operations and elapsed time with cancellation points, yielding well before the next trigger. Charge nested sizing, verification and directory enumeration against the same budget. Under pressure prioritize the affected volume and revalidate known candidates immediately. Report the remaining deficit if incomplete discovery limits recovery. Never wait for a whole scan to report a drive reading.

### 5. Persist work across checks

Keep a disposable local index with a revision, volume and scope identities, pending directory work, item identities, observed sizes and freshness. Rotate fairly between roots and resume even inside a large directory. Use stable entry identities and bounded pages with a restart strategy for changed directories, avoiding a persisted OS iterator or an ever-growing JSON rewrite. Revisit invalidated or stale branches on a rolling schedule. Count aliases once and keep blocked paths separate from queued work. Preserve prior successful timestamps with their age. Recreate corrupt state without changing consent or blocking space checks.

The index is a hint. Before any destructive batch use fresh approval, exclusion, identity, producer, lifetime, lock and file proofs from the existing cleanup path. Never resume deletion from a discovery checkpoint. A scan that loses access can still explain what remains unknown.

## Risks / Trade-offs

- A stale install or a shared cache can misidentify the owner → show evidence, withhold unsafe actions and allow exclusion.
- External commands can override suggested paths or consume the reserve → show actual coverage and residual risk. Avoid guarantees about external writers.
- A busy tree can invalidate work faster than it is indexed → cap retries per slice, rotate roots and surface persistent gaps without a false all-clear.
- Concealing legacy controls can obscure active policies → disclose active effects and provide a targeted review with explicit retirement and retained restore access.

## Migration Plan

1. Read existing settings without writes. Preserve drive goals, existing consent boundaries, pins, active reservations, tool mappings, hooks, daily jobs and quarantined data. Infer no additional grants. Present multiple or conflicting destinations for review.
2. Introduce versioned machine settings and independent history. Bind each migration preview to the original revision, tool facts and paths. Keep older binaries from applying a broader policy on downgrade by requiring unsupported versions to fail closed. Keep existing CLI legacy commands explicit and distinct.
3. For rollback, stop new scheduled work, revoke new permissions, restore only confirmed unchanged Helm-owned settings and use a reviewed compatible configuration before re-enabling an older worker. Preserve user edits and all output. Discard only rebuildable index state. No rollback can undo permanent cleanup.
