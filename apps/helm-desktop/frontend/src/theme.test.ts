import { afterEach, describe, expect, it, vi } from "vitest";

import { themeAttribute } from "./theme";

describe("mapping a persisted theme to the data-theme attribute", () => {
  afterEach(() => {
    vi.restoreAllMocks();
  });

  it("maps system to null so the media query in tokens.css keeps driving it", () => {
    expect(themeAttribute("system")).toBeNull();
  });

  it("passes explicit themes through unchanged", () => {
    expect(themeAttribute("dark")).toBe("dark");
    expect(themeAttribute("light")).toBe("light");
    expect(themeAttribute("night-helm")).toBe("night-helm");
  });

  it("falls back to system (null) for an unrecognized theme and warns", () => {
    const warn = vi.spyOn(console, "warn").mockImplementation(() => {});

    const result = themeAttribute("solarized");

    expect(result).toBeNull();
    expect(warn).toHaveBeenCalledTimes(1);
    expect(warn.mock.calls[0]?.[0]).toContain("solarized");
  });

  it("does not warn for a recognized theme", () => {
    const warn = vi.spyOn(console, "warn").mockImplementation(() => {});

    themeAttribute("dark");

    expect(warn).not.toHaveBeenCalled();
  });

  it("does not warn for system — it is a recognized value, not a fallback", () => {
    const warn = vi.spyOn(console, "warn").mockImplementation(() => {});

    themeAttribute("system");

    expect(warn).not.toHaveBeenCalled();
  });
});
