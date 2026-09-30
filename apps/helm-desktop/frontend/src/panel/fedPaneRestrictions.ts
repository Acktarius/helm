import type { PaneChromeSnapshot } from "../generated/api";

/**
 * What a pane fed with find results cannot do, and why (workspace-find-
 * redesign 4.5). The fed view is a flat overlay of hits collected from many
 * folders; core keeps sort, quick filter and selection as no-ops there so the
 * overlay never changes the folder listing underneath. The desktop disables
 * those controls and says so, instead of accepting a click or key and doing
 * nothing. Each reason names the way back: Close results.
 */
export const FED_SORT_REASON = "Find results keep the order they were found in. Close results to sort this folder.";
export const FED_FILTER_REASON = "Find results cannot be filtered here. Close results to filter this folder.";
export const FED_SELECTION_REASON = "Find results cannot be selected. Close results to select files in this folder.";
/** The strip's one-line summary of all three. */
export const FED_PANE_NOTE = "Sort, filter and selection are off for find results — Close results to use them in this folder.";

/** The pane shows fed find results (not its folder). */
export function isFedPane(chrome: Pick<PaneChromeSnapshot, "listing_kind"> | null | undefined): boolean {
  return chrome?.listing_kind === "find_results";
}

/**
 * `select.*` commands that are not the user selecting: context-menu scope
 * capture, and clearing marks (a plain background click sends it, and a fed
 * pane has none to clear).
 */
const NOT_SELECTING = new Set(["select.context_prepare", "select.context_validate", "select.clear"]);

/**
 * The reason a command does nothing in the active pane, or null when it
 * runs normally: sort (`view.sort`), quick filter (`ui.quick_filter_open`,
 * and `nav.quick_filter` with a pattern from the palette or keymap) and
 * selection (`select.*`) while that pane shows find results.
 */
export function fedPaneRestrictionFor(commandId: string, listingKind: string | null | undefined): string | null {
  if (listingKind !== "find_results") return null;
  if (commandId === "view.sort") return FED_SORT_REASON;
  if (commandId === "ui.quick_filter_open" || commandId === "nav.quick_filter") return FED_FILTER_REASON;
  if (commandId.startsWith("select.") && !NOT_SELECTING.has(commandId)) return FED_SELECTION_REASON;
  return null;
}
