import { readFileSync, existsSync } from "node:fs";
import { describe, expect, it } from "vitest";
const path = new URL("./NetworkPlaces.tsx", import.meta.url);
const component = existsSync(path) ? readFileSync(path, "utf8") : "";
const overlay = readFileSync(new URL("./LocationsOverlay.tsx", import.meta.url), "utf8");
describe("Places server browser production wiring", () => {
  it("keeps the network projection mounted while replacing the body on drill-in", () => {
    expect(overlay).toContain("<NetworkPlaces");
    expect(overlay).toContain("onDrillChange={setServerView}");
    expect(component).toContain("createNetworkBrowser");
    expect(component).toContain("props.locationsRevision");
    expect(component).toContain("Browse shares");
    expect(component).toContain("filterNetworkShares");
    expect(component).toContain("browser.browse(server)");
    expect(component).toContain('data-testid="network-share-filter"');
    expect(component).toContain('data-testid="network-back"');
    expect(component).toContain('data-testid="network-refresh"');
    expect(component).toContain('data-testid="network-manual-share"');
    expect(component).toContain('focusField: "share"');
  });
  it("uses focusable share actions outside listbox options and preserves exact targets", () => {
    expect(component).not.toContain('role="option"');
    expect(component).toContain('event.key === "ContextMenu"');
    expect(component).toContain('event.key === "F10" && event.shiftKey');
    expect(component).toContain('aria-expanded={menu() === share.address}');
    expect(component).toContain("mount.location_id");
    expect(component).toContain('shareSetupDraft(share, "edit", nickname)');
    expect(component).toContain("navigator.clipboard.writeText(share.address)");
    expect(component).toContain("share.saved_nicknames");
    expect(component).toContain("mount.disconnect_reason");
    expect(component).toContain("browser.abandon()");
    expect(component).toContain("browser.dispose()");
    expect(component).toContain("server.browse?.error");
    expect(component).toContain("server.truncated");
  });
});

it("guards shared Places activation while any location command is pending", () => {
  expect(overlay).toContain("if (busy() || networkBusy()) return;");
  expect(overlay).toContain("onBusyChange={setNetworkBusy}");
  expect(component).toContain("props.onBusyChange(next.busyShare != null)");
  expect(component).toContain("state().busyShare != null || props.disabled");
});
