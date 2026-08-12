import type { AddressedCommand, AddressedOutcome, CoreCommandGateway } from "../coreCommandGateway";
import type { PaneChromeSnapshot, PaneSide, Query, QueryResult, SortKey, WindowResult } from "../generated/api";
import { composeLocationStrip, type LocationStripItem } from "./paneLocations";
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

/** Scroll/stream hot path: exactly one bounded ListWindow query. */
export async function fetchPanelWindow(
  queryCore: CoreQuery,
  tab: number,
  request: WindowRequest,
): Promise<{ tab: number; window: WindowResult }> {
  const result = await queryCore({ ListWindow: { tab, offset: request.offset, len: request.len } });
  if (!("Window" in result)) {
    throw new Error(`expected a Window result, got ${Object.keys(result)[0]}`);
  }
  return { tab, window: result.Window };
}

/** Low-frequency registry projection, deliberately separate from listing work. */
export async function fetchLocationStrip(queryCore: CoreQuery): Promise<LocationStripItem[]> {
  const [locationsResult, connectionsResult] = await Promise.all([
    queryCore("Locations"),
    queryCore("Connections"),
  ]);
  if (!("Locations" in locationsResult)) {
    throw new Error(`expected a Locations result, got ${Object.keys(locationsResult)[0]}`);
  }
  if (!("Connections" in connectionsResult)) {
    throw new Error(`expected a Connections result, got ${Object.keys(connectionsResult)[0]}`);
  }
  return composeLocationStrip(locationsResult.Locations, connectionsResult.Connections);
}

export interface PaneChromeProjection {
  tab: number;
  chrome: PaneChromeSnapshot;
  window: WindowResult;
}
export type PaneChromeActionIntent = {
  pane: PaneSide;
  tab: number;
  refreshWorkspace: () => Promise<import("../generated/api").WorkspaceSnapshot>;
  refetch: () => Promise<PaneChromeProjection>;
  publish: (result: PaneChromeProjection) => void;
};

function addressedProjection(gateway: CoreCommandGateway, intent: PaneChromeActionIntent, mutation: import("../generated/api").Command): Promise<AddressedOutcome> {
  return gateway.addressed<PaneChromeSnapshot, WindowResult>({
    pane: intent.pane,
    tab: intent.tab,
    mutation,
    refreshWorkspace: intent.refreshWorkspace,
    refetch: intent.refetch,
    publish: intent.publish,
  });
}

/** Run a visible header action as one addressed gateway unit. */
export function sortPaneByHeader(
  gateway: CoreCommandGateway,
  intent: Omit<AddressedCommand<PaneChromeSnapshot, WindowResult>, "mutation">,
  key: SortKey,
): Promise<AddressedOutcome> {
  return gateway.addressed({ ...intent, mutation: sortHeaderCommand(key) });
}

/** Echo a core-produced cumulative target byte-for-byte. */
export function navigatePaneBreadcrumb(gateway: CoreCommandGateway, intent: PaneChromeActionIntent, target: string): Promise<AddressedOutcome> {
  return addressedProjection(gateway, intent, { Navigate: { path: target } });
}

/** Location action is chosen by the pure composer, never by availability. */
export function activatePaneLocation(gateway: CoreCommandGateway, intent: PaneChromeActionIntent, pane: PaneSide, item: LocationStripItem): Promise<AddressedOutcome> {
  if (item.action === "none") return Promise.resolve("stale");
  const mutation = item.action === "open"
    ? { Execute: { id: "locations.open", args: { id: item.locationIdForOpen, pane } } } as const
    : { Execute: { id: "connections.connect", args: { nickname: item.nickname, pane } } } as const;
  return addressedProjection(gateway, intent, mutation);
}
