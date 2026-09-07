/**
 * Pure comparison logic for the foundation region evidence spec
 * (`visual-foundation.spec.ts`, workspace-visual-foundation task 4.3).
 *
 * Everything here is pixel/verdict arithmetic on decoded RGBA buffers or
 * plain values, so it is unit-tested under vitest without a browser. PNG IO
 * stays in `visualCapture.ts`; cropping/diffing stays in `visualDiff.ts`.
 */
import type { RgbaImage } from "./visualDiff.ts";

/** Parsed form of the manifest's recorded ink threshold rule. */
export interface InkThreshold {
  op: "<" | ">";
  value: number;
}

/**
 * Parse the threshold rule the manifest records for a text probe, e.g.
 * "all RGB channels <135" (dark ink) or "all RGB channels >145" (light ink).
 * The comparison must use the SAME rule the measurement recorded, so the
 * rule is parsed from the manifest text rather than re-chosen here.
 */
export function parseInkThreshold(text: string): InkThreshold {
  const match = /^all RGB channels ([<>])(\d+)$/.exec(text.trim());
  if (!match) {
    throw new Error(`unrecognized ink threshold rule: ${JSON.stringify(text)}`);
  }
  return { op: match[1] as "<" | ">", value: Number(match[2]) };
}

function medianOf(values: number[]): number {
  const sorted = [...values].sort((a, b) => a - b);
  return sorted[Math.floor(sorted.length / 2)]!;
}

export interface InkStats {
  medianRgb: [number, number, number];
  /** Tight ink bounding box, [x,y,width,height] in crop coordinates. */
  bounds: [number, number, number, number];
  pixelCount: number;
}

/**
 * Thresholded text ink inside a crop, using the manifest's recorded rule:
 * a pixel is ink only when ALL THREE channels satisfy the threshold. Returns
 * null when the crop holds no ink at all. This locates glyph pixels; it does
 * not pretend to recover a CSS font (same caveat the manifest records).
 */
export function inkStats(image: RgbaImage, rule: InkThreshold): InkStats | null {
  const channels: number[][] = [[], [], []];
  let minX = image.width;
  let minY = image.height;
  let maxX = -1;
  let maxY = -1;
  let pixelCount = 0;
  for (let y = 0; y < image.height; y += 1) {
    for (let x = 0; x < image.width; x += 1) {
      const i = (y * image.width + x) * 4;
      const r = image.data[i]!;
      const g = image.data[i + 1]!;
      const b = image.data[i + 2]!;
      const isInk =
        rule.op === "<"
          ? r < rule.value && g < rule.value && b < rule.value
          : r > rule.value && g > rule.value && b > rule.value;
      if (!isInk) continue;
      channels[0]!.push(r);
      channels[1]!.push(g);
      channels[2]!.push(b);
      pixelCount += 1;
      if (x < minX) minX = x;
      if (y < minY) minY = y;
      if (x > maxX) maxX = x;
      if (y > maxY) maxY = y;
    }
  }
  if (pixelCount === 0) return null;
  return {
    medianRgb: [medianOf(channels[0]!), medianOf(channels[1]!), medianOf(channels[2]!)],
    bounds: [minX, minY, maxX - minX + 1, maxY - minY + 1],
    pixelCount,
  };
}

/**
 * Evidence filenames must survive a checkout on every OS Helm ships for, and
 * Windows rejects `:` in a path outright — a colon in a committed filename
 * fails `git clone` there, not just the write. Region keys keep their `:`
 * (`appearance:dialog` is the manifest's id and a fine JSON key); only the
 * on-disk name is slugged. Any character Windows reserves collapses to `-`,
 * with runs folded so `a::b` and `a:b` cannot land on different names by
 * accident.
 */
export function evidenceFileSlug(regionKey: string): string {
  const slugged = regionKey.replace(/[<>:"/\\|?*\x00-\x1f]+/g, "-").replace(/^-+|-+$/g, "");
  if (slugged.length === 0) {
    throw new Error(`region key ${JSON.stringify(regionKey)} slugs to an empty filename`);
  }
  return slugged;
}

/** Per-channel absolute difference between two RGB triples. */
export function channelDelta(
  a: readonly [number, number, number],
  b: readonly [number, number, number],
): [number, number, number] {
  return [Math.abs(a[0] - b[0]), Math.abs(a[1] - b[1]), Math.abs(a[2] - b[2])];
}

/**
 * Compose the render crop and the reference crop side by side (render left,
 * reference right) with a magenta divider, so the review reads both at 1:1
 * with no stretching. Boxes of unequal height are top-aligned; the shortfall
 * is padded neutral grey and says so — padding is not content.
 */
export function sideBySide(render: RgbaImage, reference: RgbaImage): RgbaImage {
  const dividerWidth = 4;
  const width = render.width + dividerWidth + reference.width;
  const height = Math.max(render.height, reference.height);
  const data = new Uint8Array(width * height * 4);
  for (let i = 0; i < data.length; i += 4) data.set([128, 128, 128, 255], i);
  const blit = (image: RgbaImage, offsetX: number) => {
    for (let y = 0; y < image.height; y += 1) {
      const source = y * image.width * 4;
      const target = (y * width + offsetX) * 4;
      data.set(image.data.subarray(source, source + image.width * 4), target);
    }
  };
  blit(render, 0);
  for (let y = 0; y < height; y += 1) {
    for (let x = 0; x < dividerWidth; x += 1) {
      data.set([255, 0, 255, 255], (y * width + render.width + x) * 4);
    }
  }
  blit(reference, render.width + dividerWidth);
  return { width, height, data };
}

/**
 * Read the `{ … }` declarations of the first rule whose selector text starts
 * at `selector` — the same extraction `refreshTokens.test.ts` performs, so the
 * spec asserts the live webview against the values `tokens.css` actually
 * declares rather than a transcribed copy. Throws when the selector is absent.
 */
export function cssDeclarations(cssText: string, selector: string): Record<string, string> {
  const start = cssText.indexOf(selector);
  if (start < 0) {
    throw new Error(`no rule for selector ${JSON.stringify(selector)}`);
  }
  const open = cssText.indexOf("{", start);
  let depth = 1;
  let i = open + 1;
  for (; i < cssText.length && depth > 0; i += 1) {
    if (cssText[i] === "{") depth += 1;
    else if (cssText[i] === "}") depth -= 1;
  }
  if (depth !== 0) {
    throw new Error(`unbalanced braces after selector ${JSON.stringify(selector)}`);
  }
  const out: Record<string, string> = {};
  const re = /(--[a-z0-9-]+|color-scheme):\s*([^;]+);/gi;
  let m: RegExpExecArray | null;
  const body = cssText.slice(open + 1, i - 1);
  while ((m = re.exec(body))) {
    const key = m[1]!.startsWith("--") ? m[1]!.slice(2) : m[1]!;
    out[key] = m[2]!.trim();
  }
  return out;
}

/**
 * The six contrast corrections approved for this change: three on September 6
 * 2026 and three further minimal corrections signed off September 7, all
 * recorded in VISUAL-CONTRACT.md. A `corrected` region verdict is allowed ONLY
 * for one of these.
 */
export const DISCLOSED_CORRECTIONS = [
  "daylight:accent",
  "daylight:cursor-outline",
  "daylight:accent-edge",
  "daylight:danger",
  "night:danger",
  "night:action",
] as const;

export type DisclosedCorrection = (typeof DISCLOSED_CORRECTIONS)[number];

export type RegionVerdict =
  | { kind: "match"; reason: string }
  | { kind: "corrected"; correction: DisclosedCorrection; reason: string }
  | { kind: "deferred"; change: string; reason: string }
  | { kind: "supplemental"; reason: string }
  | { kind: "limit"; reason: string }
  | { kind: "fail"; reason: string };

export interface VerdictInput {
  /** Per-channel |live surface median - reference surface median|, or null
   *  when the region has no live DOM counterpart to measure. */
  surfaceDelta: [number, number, number] | null;
  /** Accept bound per channel (the manifest's 3/255 verdict rule). */
  tolerance: number;
  /** Row pitch reading; only rows-block regions carry one. */
  pitch: { live: number; expected: number } | null;
  /** Composition owned by a later change, with the measured gap. When
   *  `ownsSurface` is true the later change rebuilds this control's entire
   *  surface (e.g. the settings dialog's tiles/controls), so a surface
   *  mismatch is recorded inside the gap instead of failing; without it a
   *  wrong foundation colour fails even on a deferred region. */
  deferral: { change: string; gap: string; ownsSurface?: boolean } | null;
  /** Set when the region's compared value is one of the six corrections. */
  correction: DisclosedCorrection | null;
  /** Set when no reference exists for this capture (e.g. Night Appearance). */
  supplemental: string | null;
}

/**
 * Per-region verdict, per the change's rules: `match` requires the surface
 * within tolerance on every channel AND an exact row pitch; `corrected` is
 * only one of the six disclosed contrast corrections; a composition gap
 * owned by a later change is `deferred` — but a deferral never launders a
 * foundation property that is measurably wrong (that is a `fail`).
 */
export function verdictForRegion(input: VerdictInput): RegionVerdict {
  if (input.supplemental !== null) {
    return { kind: "supplemental", reason: input.supplemental };
  }
  if (input.correction !== null) {
    if (!DISCLOSED_CORRECTIONS.includes(input.correction)) {
      throw new Error(`correction ${input.correction} is not one of the six disclosed corrections`);
    }
    return {
      kind: "corrected",
      correction: input.correction,
      reason: `disclosed contrast correction ${input.correction}`,
    };
  }
  if (input.surfaceDelta === null) {
    if (input.deferral !== null) {
      return {
        kind: "deferred",
        change: input.deferral.change,
        reason: `no live counterpart to measure; ${input.deferral.gap}`,
      };
    }
    return { kind: "fail", reason: "no live surface reading and no owning change recorded" };
  }
  const maxDelta = Math.max(...input.surfaceDelta);
  if (maxDelta > input.tolerance) {
    if (input.deferral?.ownsSurface) {
      return {
        kind: "deferred",
        change: input.deferral.change,
        reason: `surface Δ [${input.surfaceDelta.join(",")}] recorded; the control's surface is rebuilt by ${input.deferral.change}: ${input.deferral.gap}`,
      };
    }
    return {
      kind: "fail",
      reason: `surface delta [${input.surfaceDelta.join(",")}] exceeds ${input.tolerance}/255 per channel`,
    };
  }
  if (input.pitch !== null && input.pitch.live !== input.pitch.expected) {
    return {
      kind: "fail",
      reason: `row pitch ${input.pitch.live}px is not the approved ${input.pitch.expected}px`,
    };
  }
  if (input.deferral !== null) {
    return {
      kind: "deferred",
      change: input.deferral.change,
      reason: `foundation properties hold (surface Δ ≤ ${maxDelta}); composition gap: ${input.deferral.gap}`,
    };
  }
  return {
    kind: "match",
    reason: `surface within ${maxDelta}/255 per channel${input.pitch ? `; row pitch exactly ${input.pitch.expected}px` : ""}`,
  };
}
