/**
 * Truthful destination summary from `Observation.route`, not from
 * `JobInfo.parked_on` (that field is the conflict target — OPERATIONS.md).
 *
 * Runtime caller: `JobPanel.tsx` Active/History rows (via
 * `historyRowPresentation` / Active row dest), mounted from `main.tsx`.
 */
import type { Observation } from "../generated/api";

export function routeDestination(observation: Observation | undefined): string {
  if (!observation) return "—";
  const route = observation.route;
  if ("Transfer" in route) return route.Transfer.destination;
  if ("Rename" in route) return route.Rename.to;
  if ("MultiRename" in route) return route.MultiRename.representative_to;
  if ("Create" in route) return route.Create.path;
  if ("Remove" in route) return route.Remove.targets.representative;
  return "—";
}
