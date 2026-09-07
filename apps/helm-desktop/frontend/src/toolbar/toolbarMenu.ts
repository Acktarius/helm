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
 * NOT YET IMPLEMENTED — group-1 red half of the red/green cycle. The throw
 * below exists only so `toolbarMenu.test.ts` and
 * `toolbarOverlayAccess.source.test.ts` compile against a real shape; the
 * real projection, and wiring it into the toolbar's Settings control (and
 * removing the trigger from `FunctionKeyBar.tsx`), lands in group 2
 * (tasks.md 2.3/2.4).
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
export function toolbarMenuItems(_commands: readonly CommandInfo[]): ToolbarMenuItem[] {
  throw new Error("toolbar Settings-menu projection is not implemented yet (group 2)");
}
