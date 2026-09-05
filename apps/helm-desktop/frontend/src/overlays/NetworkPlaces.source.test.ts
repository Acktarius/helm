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

it("omits redundant Open text on connected share rows while preserving Actions Open", () => {
  const rowAction = component.match(/<span class="locations-menu__row-action">([^\n]+)<\/span>/)?.[1];
  expect(rowAction).toContain('share.mounts.length ? "" : "Connect"');
  expect(rowAction).toContain('"Working…"');
  expect(component).toContain('onClick={() => void act(share, "open", mount.location_id)}>Open');
});

it("centers share Connect text beside Actions without changing local drive rows", () => {
  const styles = readFileSync(new URL("../styles/base.css", import.meta.url), "utf8");
  expect(styles).toMatch(/\.network-places__share-line \.locations-menu__row-action\s*\{\s*align-self: center;\s*\}/);
});
