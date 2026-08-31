import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";

const source = (relative: string) =>
  readFileSync(new URL(relative, import.meta.url), "utf8");

describe("networking desktop autorun wiring", () => {
  it("drives gated late discovery through the same rendered overlay row", () => {
    const main = source("./main.tsx");
    const shell = source("../../src/lib.rs");
    const rustAutorun = source("../../src/networking_autorun.rs");
    const locationsOverlay = source("./overlays/LocationsOverlay.tsx");
    const acceptance = source("../../src/acceptance.rs");
    const autorun = main.slice(
      main.indexOf("async function runNetworkingAutorun"),
      main.indexOf("async function runConnectionsAutorun"),
    );

    expect(main).toContain("networkingAutorunRequested");
    expect(main).toContain("runNetworkingAutorun");
    expect(main).toContain("reportNetworkingResult");
    expect(autorun).toContain("releaseNetworkingDiscovery");
    expect(autorun).toContain("locationsRevision()");
    expect(autorun).toContain("locationsOverlay.querySelectorAll");
    expect(autorun).toContain("sftpRow.click()");
    expect(autorun).not.toContain("activateLocationItem(");
    expect(autorun).not.toContain("setLocationsOpen(false)");
    expect(locationsOverlay).not.toContain('execute("locations.discover"');
    expect(shell).toContain("networking_autorun_requested");
    expect(shell).toContain("release_networking_discovery");
    expect(shell).toContain("report_networking_result");
    expect(rustAutorun).toContain("release_networking_discovery");
    expect(rustAutorun).toContain("DiscoverySnapshot::default()");
    expect(rustAutorun).toContain("FakeDiscovery::scripted");
    expect(acceptance).toContain('value == "networking"');
  });
});
