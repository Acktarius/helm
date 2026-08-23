/**
 * Pure helpers for the hotlist picker overlay.
 */
import { query } from "../api";
import { execute } from "../coreCommandGateway";
import type { HotlistEntry, QueryResult } from "../generated/api";

/**
 * True when a resolved command id must open the hotlist picker instead of
 * Execute (chord bindings omit the entry name). Lives outside `keys/` so the
 * chord-purity guard stays honest — naming `hotlist.*` there would be a
 * keymap decision.
 */
export function requiresHotlistPicker(id: string): boolean {
  return id === "hotlist.go";
}

/** Load the in-memory hotlist. */
export async function loadHotlist(): Promise<HotlistEntry[]> {
  const result: QueryResult = await query("Hotlist");
  if (!("Hotlist" in result)) {
    throw new Error(`expected a Hotlist result, got ${Object.keys(result)[0]}`);
  }
  return result.Hotlist;
}

/** Add the active tab's path, then return the refreshed list. */
export async function addCurrentToHotlist(): Promise<HotlistEntry[]> {
  await execute("hotlist.add");
  return loadHotlist();
}

/** Navigate to a named hotlist entry. */
export async function goToHotlistEntry(name: string): Promise<void> {
  await execute("hotlist.go", { name });
}

/** Keep the highlight index inside `[0, count)` (or `0` when empty). */
export function clampHotlistIndex(index: number, count: number): number {
  if (count <= 0) return 0;
  if (index < 0) return 0;
  if (index >= count) return count - 1;
  return index;
}
