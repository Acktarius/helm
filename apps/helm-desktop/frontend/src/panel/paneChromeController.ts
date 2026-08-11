import type { AddressedCommand, AddressedOutcome, CoreCommandGateway } from "../coreCommandGateway";
import type { PaneChromeSnapshot, Query, QueryResult, SortKey, WindowResult } from "../generated/api";
import type { WindowRequest } from "./window";
import { sortHeaderCommand } from "./sortHeaders";

type EscapeIntent<C, W> = Omit<AddressedCommand<C, W>, "mutation" | "publish"> & {
  publish: AddressedCommand<C, W>["publish"];
  focusRows: () => void;
};

/** Pure controller seam; component event/focus wiring lands with pane chrome. */
export async function clearQuickFilterOnEscape<C, W>(
  gateway: CoreCommandGateway,
  intent: EscapeIntent<C, W>,
): Promise<AddressedOutcome> {
  const outcome = await gateway.addressed({
    pane: intent.pane,
    tab: intent.tab,
    mutation: { SetFilter: { pattern: "" } },
    refreshWorkspace: intent.refreshWorkspace,
    refetch: intent.refetch,
    publish: intent.publish,
  });
  if (outcome === "published") intent.focusRows();
  return outcome;
}


export type CoreQuery = (query: Query) => Promise<QueryResult>;
/** Fetch the exact bounded chrome/window pair displayed by one FilePanel. */
export async function fetchPanelProjection(
  queryCore: CoreQuery,
  tab: number,
  request: WindowRequest,
): Promise<{ tab: number; chrome: PaneChromeSnapshot; window: WindowResult }> {
  const [chromeResult, windowResult] = await Promise.all([
    queryCore({ PaneChrome: { tab } }),
    queryCore({ ListWindow: { tab, offset: request.offset, len: request.len } }),
  ]);
  if (!("PaneChrome" in chromeResult)) {
    throw new Error(`expected a PaneChrome result, got ${Object.keys(chromeResult)[0]}`);
  }
  if (!("Window" in windowResult)) {
    throw new Error(`expected a Window result, got ${Object.keys(windowResult)[0]}`);
  }
  return { tab, chrome: chromeResult.PaneChrome, window: windowResult.Window };
}

/** Run a visible header action as one addressed gateway unit. */
export function sortPaneByHeader(
  gateway: CoreCommandGateway,
  intent: Omit<AddressedCommand<PaneChromeSnapshot, WindowResult>, "mutation">,
  key: SortKey,
): Promise<AddressedOutcome> {
  return gateway.addressed({ ...intent, mutation: sortHeaderCommand(key) });
}
