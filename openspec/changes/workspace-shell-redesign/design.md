## Context

The shell has one command gateway, live registry-driven controls, an aggregate queue strip and global Undo. Its current bottom roster includes Find and a menu, whereas the approved image moves those actions to the top. The image shows single-job controls; existing multi-job and recovery semantics must remain honest.

## Goals / Non-Goals

**Goals:** Complete the exact approved app-owned composition and demonstrate full visual and functional acceptance.

**Non-Goals:** Custom OS window decorations, new operation policy, new backend aggregate query, lost commands, painted UI, or a replacement command gateway.

## Decisions

1. **Toolbar routes existing actions.** Place back/forward/up, Locations, New folder, Quick view, Find files and Settings in measured order/groups. Resolve active pane at activation using the existing serialized gateway and overlay helper; preserve addressed-unit guarantees. Register new command call sites in the inventory and test cross-pane overlaps.
2. **Compact live shortcuts.** Keep eight bottom actions in the pictured order. A typed presentation map supplies short labels by existing command ID; full live title appears in tooltip/accessibility. Choose key caps from live bindings, preferring Delete for trash only when it is actually bound. Preserve empty caps for unbound commands and the fn-bar-hidden preference. Relocate Find to the toolbar and Settings/Help/Themes menu to its Settings control so they remain available when the bottom bar is hidden.
3. **Activity derives real jobs.** One active job may show operation/destination and valid pause/resume/cancel actions keyed to its opaque ID. Multiple jobs show aggregate progress and open the existing job panel; never guess which job a global Pause should affect. Unknown totals remain indeterminate; recovered jobs never auto-resume. Undo remains a focusable, availability-honest global control.
4. **Native frame boundary.** Preserve native OS titlebar controls and the existing app icon. Reproduce client-area proportions; omit concept captions. Do not add fake minimize/maximize controls or a decorative extra titlebar.
5. **Final evidence is product evidence.** Use the real instrumented release build and fixture, not a browser replica. Capture canonical light/night windows plus settings in context and supplemental states. Region-by-region comparison and working pointer/keyboard loops both gate completion; regression goldens are recorded only after that acceptance.
6. **The chevron on the four labelled toolbar buttons stays.** Locations, New folder, Quick view and Find files each draw a caret-down after their label in the approved reference, but only Locations opens anything menu-like (the Locations overlay); the other three fire one command directly. The caret is therefore decorative on three of four buttons. It stays anyway: the reference images are the acceptance contract (decision 5), the toolbar region is compared pixel-region by pixel-region against them, and removing the caret changes both the glyph and the button's measured width, so a caret-less toolbar fails that comparison. The affordance mismatch is accepted as a presentation cost of matching the approved frame, not treated as a bug to fix in this change. Accessibility does not depend on it — these buttons carry no `aria-haspopup`, so assistive tech is told the truth regardless of the drawn glyph. Raised by the group-02a review; recorded here rather than left in a subagent report.

## Risks / Trade-offs

- Global toolbar acts on wrong pane → adversarial gateway tests plus real right-pane operations.
- Short labels/key caps lie after rebind → live registry data, deterministic presentation map and rebind e2e.
- Inline job controls affect wrong job → only show addressed controls for an unambiguous single job; multi-job goes to panel.
- Added Undo/refresh/menu differs from incomplete image → measured integration under enumerated contract corrections, not dropped functionality.
- OS/font differences → canonical pinned environment and honest per-platform evidence; no unsupported pixel-equality claim.

## Migration Plan

Implement after panes. Update desktop-shell, queue-ui, discoverability and e2e specs together; no backend keymap or operation migration. Preserve settings files and journal. Rollback restores the previous presentation without rewriting persisted state. Finalize updated user-guide images, ADR backlinks and evidence, then archive after all tasks pass.

## Open Questions

The final visual verdict is made on completed screenshots. No alternate visual direction remains open. If Windows/macOS runtime equipment is unavailable, state that limitation and do not label their native loops as passed.
