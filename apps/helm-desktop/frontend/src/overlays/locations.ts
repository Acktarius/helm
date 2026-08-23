/**
 * Pure helpers for the locations / drive-menu dropdown.
 */
import { query } from "../api";
import { execute } from "../coreCommandGateway";
import type { LocationInfo, QueryResult } from "../generated/api";
import type { ExecutedPane } from "../keys/resolver";
import { composeLocationStrip, type LocationStripItem } from "../panel/paneLocations";

/** Load the workspace Locations registry merged with saved connections. */
export async function loadLocationMenu(): Promise<LocationStripItem[]> {
  const locationsResult: QueryResult = await query("Locations");
  const connectionsResult: QueryResult = await query("Connections");
  if (!("Locations" in locationsResult)) {
    throw new Error(`expected a Locations result, got ${Object.keys(locationsResult)[0]}`);
  }
  if (!("Connections" in connectionsResult)) {
    throw new Error(`expected a Connections result, got ${Object.keys(connectionsResult)[0]}`);
  }
  return composeLocationStrip(locationsResult.Locations, connectionsResult.Connections);
}

/** Raw Locations query — the locations-menu autorun picks from uncomposed info. */
export async function loadLocations(): Promise<LocationInfo[]> {
  const result: QueryResult = await query("Locations");
  if (!("Locations" in result)) {
    throw new Error(`expected a Locations result, got ${Object.keys(result)[0]}`);
  }
  return result.Locations;
}

/** Open a location into the target pane via `locations.open`. */
export async function openLocation(id: string, pane: ExecutedPane): Promise<void> {
  await execute("locations.open", { id, pane });
}

/** Connect a saved connection into the target pane via `connections.connect`. */
export async function connectLocation(nickname: string, pane: ExecutedPane): Promise<void> {
  await execute("connections.connect", { nickname, pane });
}

/** Keep the highlight index inside `[0, count)` (or `0` when empty). */
export function clampLocationsIndex(index: number, count: number): number {
  if (count <= 0) return 0;
  if (index < 0) return 0;
  if (index >= count) return count - 1;
  return index;
}

/** Case-insensitive type-ahead over label (and root for mounted locations). */
export function filterLocationItems(items: readonly LocationStripItem[], needle: string): LocationStripItem[] {
  const query_ = needle.trim().toLowerCase();
  if (query_ === "") return [...items];
  return items.filter((item) =>
    item.label.toLowerCase().includes(query_)
    || (item.action === "open" && item.root?.toLowerCase().includes(query_)));
}

export interface LocationMenuSection {
  title: string;
  items: LocationStripItem[];
}

const SECTION_ORDER = ["System", "Local", "Network", "Remote", "Connections"] as const;

/** Group menu items into stable, non-empty sections. */
export function groupLocationItems(items: readonly LocationStripItem[]): LocationMenuSection[] {
  const sections: LocationMenuSection[] = [];
  for (const title of SECTION_ORDER) {
    const sectionItems = items.filter((item) =>
      item.action === "open" ? item.kind === title : title === "Connections");
    if (sectionItems.length > 0) sections.push({ title, items: sectionItems });
  }
  return sections;
}

/** The command a row confirm dispatches, or null for a connected no-op row. */
export function confirmCommand(item: LocationStripItem): "locations.open" | "connections.connect" | null {
  if (item.action === "open") return "locations.open";
  if (item.action === "connect") return "connections.connect";
  return null;
}
