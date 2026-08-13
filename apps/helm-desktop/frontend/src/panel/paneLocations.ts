import type { ConnectionInfo, LocationAvailability, LocationInfo, LocationKind, ProviderKind } from "../generated/api";
import { phosphorPaths } from "../icons/phosphor";

export type LocationStripItem =
  | { locationId: string; label: string; kind?: LocationKind; root?: string; availability: LocationAvailability; availabilityCopy: string; action: "open"; actionCopy: "Open"; locationIdForOpen: string }
  | { locationId: string; label: string; availability: LocationAvailability; availabilityCopy: string; action: "connect"; actionCopy: "Disconnected — Connect"; nickname: string }
  | { locationId: string; label: string; availability: LocationAvailability; availabilityCopy: string; action: "none"; actionCopy: "Connected" };

const providerIcons: Record<ProviderKind, string> = {
  Unknown: "unknown", System: "system", Local: "drive", Network: "network",
  Sftp: "remote", Archive: "archive", Virtual: "virtual",
};

/** Phosphor regular glyphs (ADR-0072): question, desktop, hard-drive, network, hard-drives, archive, cube. */
const providerPaths: Record<ProviderKind, readonly string[]> = {
  Unknown: [phosphorPaths.provUnknown],
  System: [phosphorPaths.provSystem],
  Local: [phosphorPaths.provLocal],
  Network: [phosphorPaths.provNetwork],
  Sftp: [phosphorPaths.provSftp],
  Archive: [phosphorPaths.provArchive],
  Virtual: [phosphorPaths.provVirtual],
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
