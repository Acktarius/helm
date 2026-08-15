import { readFileSync } from "node:fs";

import { describe, expect, it } from "vitest";

import {
  composeLocationStrip,
  locationProviderKind,
  locationRowAriaLabel,
} from "../panel/paneLocations";

const component = readFileSync(new URL("./LocationsOverlay.tsx", import.meta.url), "utf8");
const styles = readFileSync(new URL("../styles/base.css", import.meta.url), "utf8");
const webkit = readFileSync(new URL("../../e2e/live-pane-chrome.spec.ts", import.meta.url), "utf8");

describe("LocationsOverlay capacity rows", () => {
  it("maps every mounted location kind to the shared provider glyph vocabulary", () => {
    expect((["System", "Local", "Network", "Remote"] as const).map(locationProviderKind)).toEqual([
      "System",
      "Local",
      "Network",
      "Sftp",
    ]);
  });

  it("includes capacity in mounted row labels without changing connection labels", () => {
    const [mounted, connection] = composeLocationStrip(
      [{
        id: "loc:local:/",
        label: "Fixture drive",
        root: "/",
        kind: "Local",
        availability: "Available",
        total_bytes: 256 * 1024 ** 3,
        available_bytes: 12 * 1024 ** 3,
      }],
      [{
        nickname: "box",
        host: "box.test",
        port: 22,
        username: "me",
        remote_root: "/",
        auto_reconnect: false,
        kind: "sftp",
        credential_present: true,
        location_id: "loc:sftp:me@box.test:22/",
        connected: false,
        availability: "Unknown",
      }],
    );

    expect(mounted).toBeDefined();
    expect(connection).toBeDefined();
    if (!mounted || !connection) throw new Error("capacity row fixtures were not composed");
    expect(locationRowAriaLabel(mounted)).toBe("Fixture drive: Available; 12.0 GiB free of 256 GiB; Open");
    expect(locationRowAriaLabel(connection)).toBe("box: Availability unknown; Disconnected — Connect");
  });

  it("renders the shared provider geometry, capacity copy, and only determinate fills", () => {
    expect(component).toContain("locationProviderKind");
    expect(component).toContain("providerGlyph");
    expect(component).toContain('data-testid="location-provider-glyph"');
    expect(component).toContain("location.capacityCopy");
    expect(component).toContain('data-testid="location-space-track"');
    expect(component).toContain('data-testid="location-space-fill"');
    expect(component).toContain("location.usedRatio != null");
    expect(component).toContain("locationRowAriaLabel(item)");
  });

  it("uses the existing progress colors for a slim location capacity track", () => {
    const rules = styles.match(/\.locations-menu__space-[^{]+\{[^}]*\}/gs)?.join("\n") ?? "";
    expect(rules).toContain("height: 4px");
    expect(rules).toContain("background: var(--surface-sunken)");
    expect(rules).toContain("background: var(--accent)");
    expect(rules).not.toMatch(/#[0-9a-f]{3,8}|rgba?\(|hsla?\(/i);
  });

  it("keeps a real WebKit assertion for glyph, capacity text, and determinate fill", () => {
    expect(webkit).toContain('getByTestId("location-provider-glyph")');
    expect(webkit).toContain('locator(".locations-menu__capacity", { hasText: "free of" })');
    expect(webkit).toContain('getByTestId("location-space-track")');
    expect(webkit).toContain('getByTestId("location-space-fill")');
    expect(webkit).toContain('expect(locationLabel).toContain("free of")');
    expect(webkit).toContain("expect(fillBox!.width).toBeGreaterThan(0)");
  });
});
