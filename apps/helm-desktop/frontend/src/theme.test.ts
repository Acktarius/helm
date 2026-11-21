import { afterEach, describe, expect, it, vi } from "vitest";

import { cursorStyleAttribute, densityAttribute, themeAttribute, themeCycleAutorunSucceeded } from "./theme";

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

describe("mapping a persisted density to the data-density attribute", () => {
  afterEach(() => {
    vi.restoreAllMocks();
  });

  it("maps default to null so the base row grid in tokens.css keeps driving it", () => {
    expect(densityAttribute("default")).toBeNull();
  });

  it("passes explicit densities through unchanged", () => {
    expect(densityAttribute("compact")).toBe("compact");
    expect(densityAttribute("comfortable")).toBe("comfortable");
  });

  it("falls back to default (null) for an unrecognized density and warns", () => {
    const warn = vi.spyOn(console, "warn").mockImplementation(() => {});

    const result = densityAttribute("cozy");

    expect(result).toBeNull();
    expect(warn).toHaveBeenCalledTimes(1);
    expect(warn.mock.calls[0]?.[0]).toContain("cozy");
  });

  it("does not warn for default — it is a recognized value, not a fallback", () => {
    const warn = vi.spyOn(console, "warn").mockImplementation(() => {});

    densityAttribute("default");

    expect(warn).not.toHaveBeenCalled();
  });
});

describe("mapping a persisted cursor style to the data-cursor-style attribute", () => {
  afterEach(() => {
    vi.restoreAllMocks();
  });

  it("maps outline to null so the shipped 2px outline in base.css keeps driving it", () => {
    expect(cursorStyleAttribute("outline")).toBeNull();
  });

  it("passes explicit cursor styles through unchanged", () => {
    expect(cursorStyleAttribute("thin")).toBe("thin");
    expect(cursorStyleAttribute("bar")).toBe("bar");
    expect(cursorStyleAttribute("underline")).toBe("underline");
  });

  it("falls back to outline (null) for an unrecognized cursor style and warns", () => {
    const warn = vi.spyOn(console, "warn").mockImplementation(() => {});

    const result = cursorStyleAttribute("glow");

    expect(result).toBeNull();
    expect(warn).toHaveBeenCalledTimes(1);
    expect(warn.mock.calls[0]?.[0]).toContain("glow");
  });
});

describe("judging whether HELM_UI_AUTORUN=theme-cycle actually flipped the theme", () => {
  it("succeeds when the resolved attribute differs after execute(\"ui.theme_cycle\")", () => {
    expect(themeCycleAutorunSucceeded(null, "dark")).toBe(true);
    expect(themeCycleAutorunSucceeded("dark", "light")).toBe(true);
    expect(themeCycleAutorunSucceeded("night-helm", null)).toBe(true);
  });

  it("fails when the attribute is unchanged — the guard a no-op dispatch must trip", () => {
    // The exact case a stub handler (or a dispatch that silently failed to
    // persist, or a re-apply that never ran) would produce: `before` and
    // `after` read the same value because nothing really happened.
    expect(themeCycleAutorunSucceeded("dark", "dark")).toBe(false);
    expect(themeCycleAutorunSucceeded(null, null)).toBe(false);
  });
});
