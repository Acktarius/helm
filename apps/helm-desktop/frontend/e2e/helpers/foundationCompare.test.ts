/**
 * Unit tests for the foundation comparison helper. Every guard here is
 * written to fail against a no-op or single-channel mutation of the real
 * implementation — e.g. a verdict that always returns `match` fails the
 * delta-4 case, and an ink threshold that checks only the red channel fails
 * the mixed-channel pixel case.
 */
import { describe, expect, it } from "vitest";

import {
  channelDelta,
  cssDeclarations,
  DISCLOSED_CORRECTIONS,
  evidenceFileSlug,
  inkStats,
  parseInkThreshold,
  sideBySide,
  verdictForRegion,
} from "./foundationCompare";
import type { RgbaImage } from "./visualDiff";

function image(width: number, height: number, fill: [number, number, number]): RgbaImage {
  const data = new Uint8Array(width * height * 4);
  for (let i = 0; i < data.length; i += 4) data.set([...fill, 255], i);
  return { width, height, data };
}

function setPixel(img: RgbaImage, x: number, y: number, rgb: [number, number, number]): void {
  img.data.set([...rgb, 255], (y * img.width + x) * 4);
}

describe("parseInkThreshold", () => {
  it("parses the manifest's dark and light ink rules", () => {
    expect(parseInkThreshold("all RGB channels <135")).toEqual({ op: "<", value: 135 });
    expect(parseInkThreshold("all RGB channels >145")).toEqual({ op: ">", value: 145 });
  });

  it("rejects a rule it cannot parse rather than guessing", () => {
    expect(() => parseInkThreshold("dark text")).toThrow(/unrecognized ink threshold/);
    expect(() => parseInkThreshold("red channel <135")).toThrow(/unrecognized ink threshold/);
  });
});

describe("inkStats", () => {
  it("finds thresholded ink, its median and its tight bounds", () => {
    const img = image(6, 4, [250, 250, 250]);
    setPixel(img, 2, 1, [30, 40, 50]);
    setPixel(img, 4, 2, [40, 50, 60]);
    setPixel(img, 3, 2, [35, 45, 55]);
    const stats = inkStats(img, { op: "<", value: 135 });
    expect(stats).not.toBeNull();
    expect(stats!.pixelCount).toBe(3);
    expect(stats!.medianRgb).toEqual([35, 45, 55]);
    expect(stats!.bounds).toEqual([2, 1, 3, 2]);
  });

  it("requires ALL channels to satisfy the threshold", () => {
    // A mutation that checks only one channel would count (100,200,100) as
    // dark ink; with the all-channel rule it is not ink.
    const img = image(3, 1, [250, 250, 250]);
    setPixel(img, 1, 0, [100, 200, 100]);
    expect(inkStats(img, { op: "<", value: 135 })).toBeNull();
  });

  it("applies the light-ink rule symmetrically", () => {
    const img = image(3, 1, [10, 20, 30]);
    setPixel(img, 0, 0, [200, 210, 220]);
    setPixel(img, 1, 0, [200, 100, 220]);
    const stats = inkStats(img, { op: ">", value: 145 });
    expect(stats!.pixelCount).toBe(1);
    expect(stats!.medianRgb).toEqual([200, 210, 220]);
  });

  it("returns null for an ink-free crop", () => {
    expect(inkStats(image(4, 4, [250, 250, 250]), { op: "<", value: 135 })).toBeNull();
  });
});

describe("channelDelta", () => {
  it("is per-channel and absolute", () => {
    expect(channelDelta([10, 250, 0], [13, 240, 5])).toEqual([3, 10, 5]);
  });
});

describe("sideBySide", () => {
  it("places render left, a magenta divider, and reference right, padding the shorter", () => {
    const render = image(2, 2, [200, 0, 0]);
    const reference = image(3, 1, [0, 0, 200]);
    const combined = sideBySide(render, reference);
    expect(combined.width).toBe(2 + 4 + 3);
    expect(combined.height).toBe(2);
    const px = (x: number, y: number) =>
      [...combined.data.slice((y * combined.width + x) * 4, (y * combined.width + x) * 4 + 3)];
    expect(px(0, 0)).toEqual([200, 0, 0]);
    expect(px(2, 1)).toEqual([255, 0, 255]);
    expect(px(5, 1)).toEqual([255, 0, 255]);
    expect(px(6, 0)).toEqual([0, 0, 200]);
    // The reference is 1px tall; the row below it is padding, not content.
    expect(px(6, 1)).toEqual([128, 128, 128]);
  });
});

describe("cssDeclarations", () => {
  const css = ":root { --a: 1px; --b: oklch(0.5 0.1 80); }\n:root[data-theme=\"light\"] { --a: 2px; }";

  it("reads the declarations of the named rule", () => {
    expect(cssDeclarations(css, ":root {")).toEqual({ a: "1px", b: "oklch(0.5 0.1 80)" });
    expect(cssDeclarations(css, ':root[data-theme="light"]')).toEqual({ a: "2px" });
  });

  it("throws when the selector is absent rather than returning empty", () => {
    expect(() => cssDeclarations(css, ":root[data-theme=\"night-helm\"]")).toThrow(/no rule/);
  });
});

describe("verdictForRegion", () => {
  const base = {
    surfaceDelta: [1, 2, 3] as [number, number, number],
    tolerance: 3,
    pitch: null,
    deferral: null,
    correction: null,
    supplemental: null,
  };

  it("matches when every channel is within tolerance", () => {
    expect(verdictForRegion(base).kind).toBe("match");
  });

  it("fails when any channel exceeds tolerance — a no-op always-match verdict fails here", () => {
    const verdict = verdictForRegion({ ...base, surfaceDelta: [0, 4, 0] });
    expect(verdict.kind).toBe("fail");
  });

  it("fails when a rows-block pitch is not exactly the density value", () => {
    const verdict = verdictForRegion({ ...base, pitch: { live: 32, expected: 33 } });
    expect(verdict.kind).toBe("fail");
  });

  it("matches a rows-block only at the exact pitch", () => {
    const verdict = verdictForRegion({ ...base, pitch: { live: 33, expected: 33 } });
    expect(verdict.kind).toBe("match");
  });

  it("defers a composition gap to its owning change when foundation properties hold", () => {
    const verdict = verdictForRegion({
      ...base,
      deferral: { change: "workspace-pane-redesign", gap: "capacity sits above the filter strip" },
    });
    expect(verdict).toMatchObject({ kind: "deferred", change: "workspace-pane-redesign" });
  });

  it("never launders a wrong foundation colour through a deferral", () => {
    const verdict = verdictForRegion({
      ...base,
      surfaceDelta: [9, 0, 0],
      deferral: { change: "workspace-pane-redesign", gap: "composition" },
    });
    expect(verdict.kind).toBe("fail");
  });

  it("records a surface mismatch inside the gap only when the later change owns the surface", () => {
    const verdict = verdictForRegion({
      ...base,
      surfaceDelta: [40, 40, 40],
      deferral: { change: "workspace-settings-redesign", gap: "text rows, not visual tiles", ownsSurface: true },
    });
    expect(verdict).toMatchObject({ kind: "deferred", change: "workspace-settings-redesign" });
    expect(verdict.kind === "deferred" && verdict.reason).toContain("[40,40,40]");
  });

  it("fails a missing region with no owning change", () => {
    expect(verdictForRegion({ ...base, surfaceDelta: null }).kind).toBe("fail");
  });

  it("defers a missing region that has an owning change", () => {
    const verdict = verdictForRegion({
      ...base,
      surfaceDelta: null,
      deferral: { change: "workspace-shell-redesign", gap: "no toolbar strip exists" },
    });
    expect(verdict).toMatchObject({ kind: "deferred", change: "workspace-shell-redesign" });
  });

  it("allows corrected only for the six disclosed corrections", () => {
    for (const correction of DISCLOSED_CORRECTIONS) {
      expect(verdictForRegion({ ...base, correction }).kind).toBe("corrected");
    }
    expect(() =>
      verdictForRegion({ ...base, correction: "daylight:surface-base" as never }),
    ).toThrow(/not one of the six/);
  });

  it("marks captures with no reference as supplemental, never as match", () => {
    const verdict = verdictForRegion({ ...base, supplemental: "no Night appearance reference" });
    expect(verdict.kind).toBe("supplemental");
  });
});

describe("evidenceFileSlug", () => {
  it("replaces the characters Windows rejects in a path", () => {
    // A colon in a committed filename fails `git clone` on Windows, and Helm
    // ships a Windows build — so the region key's `:` must not reach disk.
    expect(evidenceFileSlug("appearance:dialog")).toBe("appearance-dialog");
    for (const char of ['<', '>', ':', '"', "/", "\\", "|", "?", "*"]) {
      expect(evidenceFileSlug(`a${char}b`), `${char} must be slugged`).toBe("a-b");
    }
  });

  it("leaves an already-safe key untouched", () => {
    expect(evidenceFileSlug("left-rows-block")).toBe("left-rows-block");
    expect(evidenceFileSlug("workspace-1024x768")).toBe("workspace-1024x768");
  });

  it("folds runs and trims, so two keys cannot differ only by separator count", () => {
    expect(evidenceFileSlug("a::b")).toBe(evidenceFileSlug("a:b"));
    expect(evidenceFileSlug(":lead:")).toBe("lead");
  });

  it("refuses a key that would slug to an empty filename", () => {
    expect(() => evidenceFileSlug(":::")).toThrow(/empty filename/);
  });
});
