/**
 * Pure helpers for the directory history overlay.
 */
import { query } from "../api";
import { dispatch } from "../coreCommandGateway";
import type { QueryResult, TabHistory } from "../generated/api";

export type HistorySection = "back" | "forward";

export interface HistoryRow {
  section: HistorySection;
  path: string;
}

/** Load the active tab's back/forward stacks. */
export async function loadTabHistory(): Promise<TabHistory> {
  const result: QueryResult = await query("TabHistory");
  if (!("TabHistory" in result)) {
    throw new Error(`expected a TabHistory result, got ${Object.keys(result)[0]}`);
  }
  return result.TabHistory;
}

/**
 * Flatten stacks into labeled rows for the picker — back first, then forward,
 * preserving oldest-first order from the query.
 */
export function flattenHistoryRows(history: TabHistory): HistoryRow[] {
  return [
    ...history.back.map((path) => ({ section: "back" as const, path })),
    ...history.forward.map((path) => ({ section: "forward" as const, path })),
  ];
}

/** Navigate the active tab to a chosen history path. */
export async function navigateToHistoryPath(path: string): Promise<void> {
  await dispatch({ Navigate: { path } });
}
