import { displayPath } from "./nativePath";
import type { PaneRoute, TabSnapshot } from "./generated/api";

export function paneRouteLabel(route: PaneRoute): string {
  switch (route.kind) {
    case "file": return displayPath(route.path);
    case "network": return "Network";
    case "server": return route.host;
    // N14 (workspace-network-recovery task 5.1): the pane body is
    // `UnavailablePanel`; the tab label keeps naming the retained path.
    case "unavailable": return displayPath(route.path);
    case "trash": return "Trash";
  }
}

export function isTrashRoute(route: PaneRoute): route is Extract<PaneRoute, { kind: "trash" }> {
  return route.kind === "trash";
}

type FileTabSnapshot = TabSnapshot & { path: string; total: number };
/** Only a real file route may mount FilePanel or provide a file destination. */
export function fileTabSnapshot(tab: TabSnapshot): FileTabSnapshot | null {
  if (tab.route.kind !== "file" || tab.path == null || tab.total == null) return null;
  return tab as FileTabSnapshot;
}
