import type { ConnectionInfo, LocationAvailability, LocationInfo, LocationKind, ProviderKind } from "../generated/api";
import { phosphorPaths } from "../icons/phosphor";

export type LocationStripItem =
  | { locationId: string; label: string; kind: LocationKind; root: string; totalBytes: number | null; availableBytes: number | null; capacityCopy: string; usedRatio: number | null; availability: LocationAvailability; availabilityCopy: string; action: "open"; actionCopy: "Open"; locationIdForOpen: string }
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

/** Locations use `Remote`; the shared provider glyph vocabulary calls that kind `Sftp`. */
export function locationProviderKind(kind: LocationKind): ProviderKind {
  return kind === "Remote" ? "Sftp" : kind;
}

/** Provider label is core-owned; only the icon presentation is selected here. */
export function providerPresentation(kind: ProviderKind, coreLabel: string) {
  return { icon: providerIcons[kind], label: coreLabel };
}

/** Network-backed providers share one accent; identity text stays core-owned. */
export function providerChipClass(kind: ProviderKind): string {
  return kind === "Network" || kind === "Sftp"
    ? "panel__provider panel__provider--accent"
    : "panel__provider";
}

export function availabilityCopy(value: LocationAvailability): string {
  switch (value) {
    case "Available": return "Available";
    case "Unavailable": return "Unavailable";
    case "Unknown": return "Availability unknown";
  }
}

const BINARY_UNITS = ["B", "KiB", "MiB", "GiB", "TiB"] as const;

/** Format a byte count with binary units; capacity copy can request a fixed decimal. */
export function formatBinaryBytes(bytes: number, style: "compact" | "one-decimal" = "compact"): string {
  const safeBytes = Math.max(0, bytes);
  let value = safeBytes;
  let unit = 0;
  while (value >= 1024 && unit < BINARY_UNITS.length - 1) {
    value /= 1024;
    unit += 1;
  }
  if (unit === 0) return `${Math.round(value)} ${BINARY_UNITS[unit]}`;
  const fractionDigits = style === "one-decimal" || !Number.isInteger(value) ? 1 : 0;
  return `${value.toFixed(fractionDigits)} ${BINARY_UNITS[unit]}`;
}

/** Used fraction for a determinate bar; stale or inconsistent free space is clamped. */
export function usedSpaceRatio(totalBytes?: number | null, availableBytes?: number | null): number | null {
  if (totalBytes == null || availableBytes == null || totalBytes <= 0) return null;
  const available = Math.min(totalBytes, Math.max(0, availableBytes));
  return (totalBytes - available) / totalBytes;
}

export function capacityPresentation(
  totalBytes?: number | null,
  availableBytes?: number | null,
): { copy: string; usedRatio: number | null } {
  const ratio = usedSpaceRatio(totalBytes, availableBytes);
  if (totalBytes == null || availableBytes == null) {
    return { copy: "Space unknown", usedRatio: null };
  }
  const available = Math.min(totalBytes, Math.max(0, availableBytes));
  return {
    copy: `${formatBinaryBytes(available, "one-decimal")} free of ${formatBinaryBytes(totalBytes)}`,
    usedRatio: ratio,
  };
}

/** Keep the row's visual capacity text in the option's accessible name. */
export function locationRowAriaLabel(item: LocationStripItem): string {
  if (item.action === "open") {
    return `${item.label}: ${item.availabilityCopy}; ${item.capacityCopy}; ${item.actionCopy}`;
  }
  return `${item.label}: ${item.availabilityCopy}; ${item.actionCopy}`;
}

/** Pure identity composer. Registry records are bounded by configuration/OS, not directory size. */
export function composeLocationStrip(locations: readonly LocationInfo[], connections: readonly ConnectionInfo[]): LocationStripItem[] {
  const items: LocationStripItem[] = [];
  const seen = new Set<string>();
  for (const location of locations) {
    if (seen.has(location.id)) continue;
    seen.add(location.id);
    const capacity = capacityPresentation(location.total_bytes, location.available_bytes);
    items.push({ locationId: location.id, label: location.label, kind: location.kind, root: location.root,
      totalBytes: location.total_bytes ?? null, availableBytes: location.available_bytes ?? null,
      capacityCopy: capacity.copy, usedRatio: capacity.usedRatio, availability: location.availability,
      availabilityCopy: availabilityCopy(location.availability), action: "open", actionCopy: "Open", locationIdForOpen: location.id });
  }
  for (const connection of connections) {
    const mounted = items.find((item) => item.action === "open" && item.locationId === connection.location_id);
    if (mounted && mounted.action === "open") {
      mounted.label = connection.nickname;
      continue;
    }
    const common = { locationId: connection.location_id, label: connection.nickname, availability: connection.availability,
      availabilityCopy: availabilityCopy(connection.availability) };
    items.push(connection.connected
      ? { ...common, action: "none", actionCopy: "Connected" }
      : { ...common, action: "connect", actionCopy: "Disconnected — Connect", nickname: connection.nickname });
  }
  return items;
}
