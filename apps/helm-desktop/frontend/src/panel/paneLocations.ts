import type { ConnectionInfo, LocationAvailability, LocationInfo, LocationKind, ProviderKind } from "../generated/api";

export type LocationStripItem =
  | { locationId: string; label: string; kind?: LocationKind; root?: string; availability: LocationAvailability; availabilityCopy: string; action: "open"; actionCopy: "Open"; locationIdForOpen: string }
  | { locationId: string; label: string; availability: LocationAvailability; availabilityCopy: string; action: "connect"; actionCopy: "Disconnected — Connect"; nickname: string }
  | { locationId: string; label: string; availability: LocationAvailability; availabilityCopy: string; action: "none"; actionCopy: "Connected" };

const providerIcons: Record<ProviderKind, string> = {
  Unknown: "unknown", System: "system", Local: "drive", Network: "network",
  Sftp: "remote", Archive: "archive", Virtual: "virtual",
};

const providerPaths: Record<ProviderKind, readonly string[]> = {
  Unknown: ["M6.2 5.8a2 2 0 1 1 3.2 1.6C8.5 8 8 8.5 8 9.5M8 12h.01"],
  System: ["M2.5 3.5h11v9h-11z", "M5 6h6M5 9h4"],
  Local: ["M3 2.5h10v11H3z", "M5 10.5h6M10.5 5.5h.01"],
  Network: ["M8 2.5v3M3.5 7h9M3.5 7v3M12.5 7v3", "M1.8 10h3.4v3H1.8zM10.8 10h3.4v3h-3.4zM6.3 2h3.4v3H6.3z"],
  Sftp: ["M2.5 8a3 3 0 0 1 3-3h2", "M13.5 8a3 3 0 0 0-3-3h-1", "M5 11h6", "M8 8v5"],
  Archive: ["M2.5 4h11v9h-11z", "M2 2h12v2H2z", "M6.5 7h3"],
  Virtual: ["M8 1.8 13.5 5v6L8 14.2 2.5 11V5z", "M2.5 5 8 8.2 13.5 5M8 8.2v6"],
};

/** Visible SVG geometry owned by provider kind; every kind is intentionally distinct. */
export function providerGlyph(kind: ProviderKind): { paths: readonly string[] } {
  return { paths: providerPaths[kind] };
}

/** Provider label is core-owned; only the icon presentation is selected here. */
export function providerPresentation(kind: ProviderKind, coreLabel: string) {
  return { icon: providerIcons[kind], label: coreLabel };
}

export function availabilityCopy(value: LocationAvailability): string {
  switch (value) {
    case "Available": return "Available";
    case "Unavailable": return "Unavailable";
    case "Unknown": return "Availability unknown";
  }
}

/** Pure identity composer. Registry records are bounded by configuration/OS, not directory size. */
export function composeLocationStrip(locations: readonly LocationInfo[], connections: readonly ConnectionInfo[]): LocationStripItem[] {
  const items: LocationStripItem[] = [];
  const seen = new Set<string>();
  for (const location of locations) {
    if (seen.has(location.id)) continue;
    seen.add(location.id);
    items.push({ locationId: location.id, label: location.label, kind: location.kind, root: location.root, availability: location.availability,
      availabilityCopy: availabilityCopy(location.availability), action: "open", actionCopy: "Open", locationIdForOpen: location.id });
  }
  for (const connection of connections) {
    if (seen.has(connection.location_id)) continue;
    seen.add(connection.location_id);
    const common = { locationId: connection.location_id, label: connection.nickname, availability: connection.availability,
      availabilityCopy: availabilityCopy(connection.availability) };
    items.push(connection.connected
      ? { ...common, action: "none", actionCopy: "Connected" }
      : { ...common, action: "connect", actionCopy: "Disconnected — Connect", nickname: connection.nickname });
  }
  return items;
}
