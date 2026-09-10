## Context

The audited mouse path places a cursor then invokes `nav.enter`, which intentionally ignores ordinary files. `file.open_system` already delegates local file association opening to `helm-platform`; it is not proof that runnable binaries/scripts execute on every platform. File handoffs already validate listing source identity and generation.

## Goals / Non-Goals

**Goals:** double-click and Enter activate exactly one intended item, and failures produce visible reasons.

**Non-Goals:** opening an entire marked set, changing F3/F4, automatic remote downloads, changing archive sniffing, or changing navigation-only `nav.enter` semantics.

## Decisions

1. Add shared `file.activate`. Enter dispatches it; mouse activation supplies a bounded rendered source reference (pane/tab, source identity, generation and view index) using existing handoff conventions. Core validates and resolves the clicked target and cursor coherently, then prepares one activation plan. Do not re-read whichever cursor happens to be current after asynchronous work. Keyboard uses the current row. User keymap overrides still win.
2. Dispatch by target semantics: flagged parent goes up; normal directory enters; supported archive follows existing validated mount/browse logic; OS-runnable application launches; ordinary local file opens with its association. Preserve Find-result activation's established reveal-parent-and-cursor behavior. Keep `nav.enter` and Ctrl+PageDown navigation-only so existing scripts and archive contracts remain valid. Archives take priority over OS opening; a corrupt supported archive reports its existing error.
3. Keep classification and launch planning at core/platform boundaries, on explicit activation rather than during listing/hover. POSIX executable regular files use direct execution with exact argument vectors and the containing directory as working directory; respect execute permissions and interpreter/shebang validation. macOS application bundles use the native application launch path. Windows runnable targets use the platform's executable/association rules through an appropriate native adapter. Do not concatenate shell commands or infer runnability from a Unix extension alone; unsupported script/launcher formats receive a typed refusal rather than an invented shell fallback. Record the supported platform/type matrix in user docs.
4. Reuse the existing associated-file opener without changing `file.open_system`'s public meaning or SMB assistance. Launch off the workspace lock, detached from workspace lifetime. Distinguish accepted OS handoff from confirmed application startup: report spawn/association failures that the OS exposes, and never claim that a detached process necessarily rendered a window. Non-OS-mapped remote/archive members refuse with a useful reason and existing View/Copy alternatives.
5. Native double-click must produce one activation, never one per click. Checkboxes, menus and active rename inputs suppress row activation. For OS handoffs keep unrelated marks and Helm's logical pane focus; the launched application can take OS focus. Navigating folders/archives follows existing selection reset rules.

## Risks / Trade-offs

- Shell metacharacters in paths → exact-argv tests and harmless native marker executables.
- Different platform execution formats → fake platform coverage plus native evidence per tested OS; compile success is not launch validation.
- Entry replacement or pane change between clicks and launch → validate source identity/generation and refuse stale intent.
- Existing Find behavior → explicit regression test; coordinate later with `workspace-find-redesign` without absorbing it.

## Migration Plan

Can proceed independently of completion reconciliation. Update command registry/default keymap, CLI/TUI consumers, desktop gateway and schema snapshots together. Coordinate the parent flag with `pane-parent-entry` and input ownership with `pane-inline-rename`. Preserve explicit `nav.enter` callers. Roll back command/bindings/consumers together if required; no persistent state migration.

## Open Questions

No interaction decision is left open. Determine native associated-app/marker fixture support from the existing harness before implementation; any new infrastructure remains subject to the repository's product-loop rule.

## DEFERRED

**Enter during inline rename vs launch** is owned by `pane-inline-rename` task 3.3. Inline rename is not shipped here. This change keeps overlay/input Enter ownership so a name prompt (and other overlays) consume Enter instead of launching; it does not prove that Enter on an in-row rename of a runnable filename saves without creating a launch marker.
