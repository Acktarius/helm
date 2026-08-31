import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";

const overlay = readFileSync(new URL("./LocationsOverlay.tsx", import.meta.url), "utf8");
const locations = readFileSync(new URL("./locations.ts", import.meta.url), "utf8");
const connectionsOverlay = readFileSync(new URL("./ConnectionsOverlay.tsx", import.meta.url), "utf8");
const main = readFileSync(new URL("../main.tsx", import.meta.url), "utf8");

describe("LocationsOverlay discovery production wiring", () => {
  it("reads cached discovery on mount and refreshes the still-open menu by revision", () => {
    expect(overlay).toContain("loadLocationMenuFlow");
    expect(overlay).toContain("createDiscoverySnapshotRefresh");
    expect(overlay).toContain("props.locationsRevision");
    expect(main).toContain("onLocationsChanged");
    expect(main).toContain("locationsRevision={locationsRevision()}");
    expect(main).toContain("unlistenLocations");
    expect(locations).not.toContain('execute("locations.discover"');
    expect(overlay).not.toContain("Browsing for network services");
    expect(overlay).toContain('aria-label="Discovered locations"');
    expect(overlay).toContain('role="status"');
    expect(overlay).toContain('role="alert"');
    expect(overlay).toContain("discovery().errors");
    expect(overlay.indexOf("groupLocationItems(list())")).toBeLessThan(
      overlay.indexOf('aria-label="Discovered locations"'),
    );
  });

  it("renders discovered rows with accessible copy and exact inert advisory handling", () => {
    expect(overlay).toContain("locationMenuItemAriaLabel(item)");
    expect(overlay).toContain('"locations-menu__row--inert": isInertDiscoveredLocationItem(item)');
    expect(overlay).toContain("aria-disabled={isInertDiscoveredLocationItem(item)}");
    expect(overlay).toContain(
      "if (isDiscoveredLocationItem(item) && isInertDiscoveredLocationItem(item)) return;",
    );
    expect(overlay).toContain("item.actionCopy");
  });

  it("keeps discovered row identity stable for highlight and selection lookup", () => {
    expect(overlay).toContain("const discoveredItems = createMemo");
    expect(overlay).toContain("...discoveredItems()");
  });
});

describe("SFTP prefill production handoff", () => {
  it("closes Locations, opens Connections, and consumes the one-shot prefill", () => {
    expect(main).toContain("connectionPrefill");
    expect(main).toContain("onConnectionPrefill");
    expect(main).toContain("setLocationsOpen(false)");
    expect(main).toContain("setConnectionsOpen(true)");
    expect(main).toContain("onPrefillConsumed");
  });

  it("resets a fresh connection form before applying the prefill", () => {
    expect(connectionsOverlay).toContain("applyConnectionPrefill");
    expect(connectionsOverlay).toContain("props.prefill");
    expect(connectionsOverlay).toContain("props.onPrefillConsumed");
  });
});
