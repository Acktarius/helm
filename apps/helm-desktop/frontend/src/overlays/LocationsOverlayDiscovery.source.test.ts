import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";

const overlay = readFileSync(new URL("./LocationsOverlay.tsx", import.meta.url), "utf8");
const locations = readFileSync(new URL("./locations.ts", import.meta.url), "utf8");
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

describe("unified network-location handoff", () => {
  it("routes manual and discovered setup through the one close callback", () => {
    expect(overlay).toContain("onNetworkLocation: (draft: NetworkLocationDraft) => void");
    expect(overlay).toContain("confirmed = manualNetworkLocationActivation()");
    expect(overlay).toContain("requestClose()");
    expect(overlay).toContain("routeLocationActivation(outcome");
    expect(overlay).toContain("onNetworkLocation: props.onNetworkLocation");
    expect(overlay).not.toContain("props.onNetworkLocation(manualNetworkLocationActivation().draft)");
  });

  it("renders the native manual action after scrollable content and outside the location lists", () => {
    const bodyEnd = overlay.indexOf('</div>\n      <div class="locations-menu__footer" hidden={serverView()}>');
    const addButton = overlay.indexOf("<button", bodyEnd);
    expect(bodyEnd).toBeGreaterThan(overlay.indexOf('aria-label="Discovered services"'));
    expect(addButton).toBeGreaterThan(bodyEnd);
    expect(overlay.slice(addButton)).toContain("Connect to server");
    expect(overlay.slice(addButton)).toContain("onClick={addNetworkLocation}");
    expect(overlay.slice(addButton)).toContain(
      "handleManualNetworkLocationKey(event, addNetworkLocation)",
    );
    expect(overlay.slice(addButton)).not.toContain('role="listbox"');
  });

  it("uses main.tsx as the one production owner and caller of the typed draft", () => {
    expect(main).toContain('import { AddNetworkLocationOverlay } from "./overlays/AddNetworkLocationOverlay"');
    expect(main).toContain("type NetworkLocationDraft");
    expect(main).toContain(
      "createSignal<NetworkLocationDraft | null>(null)",
    );
    expect(main).toContain("onNetworkLocation={(draft) =>");
    expect(main).toContain("setNetworkLocationDraft(draft)");
    expect(main.match(/<AddNetworkLocationOverlay/g)).toHaveLength(1);
    expect(main).toContain("initialDraft={draft()}");
    expect(main).toContain("onClose={() => setNetworkLocationDraft(null)}");
    expect(main).toContain(
      'handleExecutedCommand(id, undefined, { refresh: false })',
    );
    expect(main).not.toContain("connectionPrefill");
    expect(main).not.toContain("smbMountHost");
  });
});
