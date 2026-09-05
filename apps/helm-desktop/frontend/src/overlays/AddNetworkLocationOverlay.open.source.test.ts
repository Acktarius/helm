import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
const component = readFileSync(new URL("./AddNetworkLocationOverlay.tsx", import.meta.url), "utf8");
const main = readFileSync(new URL("../main.tsx", import.meta.url), "utf8");
describe("Connect dialog primary action and pane refresh", () => {
  it("places Cancel, Save only and Connect and open together in the footer", () => {
    const footer = component.slice(component.indexOf('class="shell-overlay__actions add-network-location-overlay__actions"'));
    for (const text of ["Cancel", "Save only", "Connect and open", "connectOpen()", "saveOnly()"]) expect(footer).toContain(text);
    expect(component).not.toContain("Save SFTP connection");
    expect(component).not.toContain("System file manager opened.");
    expect(component).toContain("<summary>Connection details</summary>");
    expect(component).toContain("Copy command");
  });
  it("refreshes the workspace on opened navigation and keeps save-only refresh suppression", () => {
    const integration = main.slice(main.indexOf("<AddNetworkLocationOverlay"), main.indexOf("<SettingsOverlay"));
    expect(integration).toContain("onOpened=");
    expect(integration).toContain('handleExecutedCommand("locations.connect", locationsPane())');
    expect(integration).toContain("{ refresh: false }");
  });
});
