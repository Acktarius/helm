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
/**
 * Refresh re-opens the tab at its folder, which would drop the results
 * (core's `nav.refresh` is not a no-op over the overlay): refused before it
 * is dispatched, with the two ways to get what was meant.
 */
export const FED_REFRESH_REASON =
  "Find results are not refreshed here. Edit search to search again, or Close results to refresh this folder.";
/** The strip's one-line summary of all four. */
export const FED_PANE_NOTE =
  "Sort, filter, selection and Refresh are off for find results — Close results to use them in this folder.";

/** The pane shows fed find results (not its folder). */
export function isFedPane(chrome: Pick<PaneChromeSnapshot, "listing_kind"> | null | undefined): boolean {
  return chrome?.listing_kind === "find_results";
}

/**
 * What the quick filter field shows: the folder's filter (or the user's
 * draft of it), except in a fed pane — core keeps the folder's filter under
 * the overlay for Close results, but it is not applied to the hits, so
 * showing it would claim a filter the rows do not have.
 */
export function visibleFilterText(
  chrome: Pick<PaneChromeSnapshot, "listing_kind"> | null | undefined,
  draft: string,
): string {
  return isFedPane(chrome) ? "" : draft;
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
  if (commandId === "nav.refresh") return FED_REFRESH_REASON;
  if (commandId === "view.sort") return FED_SORT_REASON;
  if (commandId === "ui.quick_filter_open" || commandId === "nav.quick_filter") return FED_FILTER_REASON;
  if (commandId.startsWith("select.") && !NOT_SELECTING.has(commandId)) return FED_SELECTION_REASON;
  return null;
}

/** Commands whose dispatch would end the fed view — refused before core sees them. */
const REFUSED_BEFORE_DISPATCH = new Set(["nav.refresh"]);

/**
 * The shell's pre-dispatch action for a resolved command (the resolver's
 * `captureShellAction`, and Commands): in a fed pane, a command that would
 * silently end the results is refused here and its reason said — nothing is
 * dispatched; anything else goes on to `next` (the clipboard's own capture).
 */
export function guardFedPaneDispatch(
  listingKind: () => string | null | undefined,
  say: (text: string) => void,
  next: (id: string) => Promise<boolean>,
): (id: string) => Promise<boolean> {
  return async (id) => {
    if (REFUSED_BEFORE_DISPATCH.has(id)) {
      const reason = fedPaneRestrictionFor(id, listingKind());
      if (reason != null) {
        say(reason);
        return true;
      }
    }
    return next(id);
  };
}
