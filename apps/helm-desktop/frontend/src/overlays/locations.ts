/**
 * Pure helpers for the locations / drive-menu overlay.
 */
import { query } from "../api";
import { execute } from "../coreCommandGateway";
import type { LocationInfo, QueryResult } from "../generated/api";
import type { ExecutedPane } from "../keys/resolver";

/** Load the workspace Locations registry. */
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

/** Keep the highlight index inside `[0, count)` (or `0` when empty). */
export function clampLocationsIndex(index: number, count: number): number {
  if (count <= 0) return 0;
  if (index < 0) return 0;
  if (index >= count) return count - 1;
  return index;
}
