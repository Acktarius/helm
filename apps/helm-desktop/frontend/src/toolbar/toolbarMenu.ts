/**
 * Pure model for the toolbar's Settings-control menu (workspace-shell-redesign).
 *
 * This is today's fn-bar right-end menu (`fnbar/fnBar.ts` `FN_BAR_MENU_COMMAND_IDS`
 * / `fnBarMenuItems`), relocated: the same three command ids, still routed
 * through the shared overlay helper (`overlays/routing.ts`), but reachable
 * from the toolbar's Settings control instead, so Find/menu access survives
 * with the fn-bar hidden (desktop-discoverability spec: "the former bottom
 * menu SHALL relocate to the toolbar's Settings control" and "SHALL use an
 * ordered command-id roster and derive each visible title from the live
 * `Query::Commands` result rather than hardcoded labels").
 *
 * Real caller: `main.tsx` projects the live `fnBarCommands()` registry
 * through this at the `<Toolbar>` call site (`menuItems={toolbarMenuItems(...)}`)
 * and `Toolbar.tsx` renders the result as the Settings control's dropdown.
 * Removing the old trigger from `FunctionKeyBar.tsx` is task 2.3/2.4's own
 * diff, not this module's.
 */
import type { CommandInfo } from "../generated/api";

/** Same three ids as today's fn-bar menu — relocated, not renamed or reordered. */
export const TOOLBAR_MENU_COMMAND_IDS = [
  "ui.settings_open",
  "ui.help_open",
  "ui.theme_cycle",
] as const;

export interface ToolbarMenuItem {
  id: string;
  /** Live registry title — never a hardcoded label. */
  title: string;
}

/** Project the ordered menu-id roster onto the live command registry. */
export function toolbarMenuItems(commands: readonly CommandInfo[]): ToolbarMenuItem[] {
  const byId = new Map(commands.map((command) => [command.id, command]));
  return TOOLBAR_MENU_COMMAND_IDS.map((id) => ({
    id,
    title: byId.get(id)?.title ?? id,
  }));
}
