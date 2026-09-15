import type { PaneRoute, TabSnapshot } from "./generated/api";

export function paneRouteLabel(route: PaneRoute): string {
  switch (route.kind) {
    case "file": return route.path;
    case "network": return "Network";
    case "server": return route.host;
    // Compile-level only: real presentation of Unavailable (breadcrumb,
    // stale-context label, cause-specific actions) is group 5's task
    // (workspace-network-recovery, N14).
    case "unavailable": return route.path;
  }
}

type FileTabSnapshot = TabSnapshot & { path: string; total: number };
/** Only a real file route may mount FilePanel or provide a file destination. */
export function fileTabSnapshot(tab: TabSnapshot): FileTabSnapshot | null {
  if (tab.route.kind !== "file" || tab.path == null || tab.total == null) return null;
  return tab as FileTabSnapshot;
}
