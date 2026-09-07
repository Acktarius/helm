/**
 * Foundation region evidence for the workspace visual foundation (task 4.3):
 * captures the real product in its pinned reference states — Daylight and
 * Night workspaces, cursor/selection and inactive-pane states, the Appearance
 * dialog in both themes, all three densities — and compares every
 * foundation-owned region against the approved reference rasters, writing
 * per-region evidence under
 * `design/workspace-refresh/evidence/workspace-visual-foundation/foundation/`.
 *
 * Contract: design/workspace-refresh/VISUAL-CONTRACT.md. Regions are compared
 * by surface colour, text ink, row pitch and edge geometry — never by
 * whole-page pixel identity (the reference frame is 1534×918 client px, the
 * harness window 1280×800). Composition owned by changes 2-4
 * (workspace-pane/shell/settings-redesign) is recorded as `deferred:<change>`
 * with the measured gap, never hidden and never called a pass.
 *
 * Change: openspec/changes/workspace-visual-foundation.
 */
import { execFile } from "node:child_process";
import { mkdir, readFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { promisify } from "node:util";

import { startDesktopWithFixture, stopDesktop, type RunningDesktop } from "./helpers/app.ts";
import {
  channelDelta,
  cssDeclarations,
  evidenceFileSlug,
  inkStats,
  parseInkThreshold,
  sideBySide,
  verdictForRegion,
  type RegionVerdict,
} from "./helpers/foundationCompare.ts";
import { waitForIconsSettled } from "./helpers/iconSettle.ts";
import {
  EVIDENCE_DIR,
  REPO_ROOT,
  collectEnvironment,
  decodePng,
  encodePng,
  verifyBinaryFrontendAssets,
  writeEvidenceJson,
} from "./helpers/visualCapture.ts";
import {
  contrastRatio,
  cropRegion,
  parseCssColor,
  roundBounds,
  sampleStats,
  type RegionBounds,
  type RgbaImage,
} from "./helpers/visualDiff.ts";
import {
  createVisualReferenceFixture,
  type VisualReferenceFixture,
} from "./helpers/visualFixture.ts";
import { expect, test } from "./fixtures.ts";

const execFileAsync = promisify(execFile);

const FOUNDATION_DIR = join(EVIDENCE_DIR, "foundation");
const DESIGN_DIR = join(REPO_ROOT, "design/workspace-refresh");
const TOKENS_CSS_PATH = join(REPO_ROOT, "apps/helm-desktop/frontend/src/styles/tokens.css");

/** The verdict rule: a region matches when its live surface median is within
 *  3/255 per channel of the reference measurement (tighter than the
 *  calibrated 4/255 noise floor; the calibration observed zero noise). */
const SURFACE_TOLERANCE = 3;
/** Resolved-token vs tokens.css declaration allowance: oklch round-trip
 *  rounding through the computed style. */
const TOKEN_ROUNDTRIP = 2;
/** Fixed isolation dir so breadcrumbs (which carry the absolute path) are
 *  byte-stable across runs — the determinism check compares bytes. */
const FIXED_ISOLATION = join(tmpdir(), "helm-pw-visual-foundation");

const CHILD_ENV: NodeJS.ProcessEnv = {
  TZ: "UTC",
  LC_ALL: "C.UTF-8",
  LANG: "C.UTF-8",
  WEBKIT_DISABLE_DMABUF_RENDERER: "1",
};

// ---- manifest -------------------------------------------------------------

interface ManifestRegion {
  id: string;
  bounds: [number, number, number, number];
  surfaceSampleBounds: [number, number, number, number];
  surfaceSample: { medianRgb: [number, number, number] };
  textProbeBounds: [number, number, number, number] | null;
  textInkMeasurement?: { bounds: [number, number, number, number]; threshold: string };
}

interface ReferenceManifest {
  mapping: { densityCssPx: Record<string, number> };
  images: {
    file: string;
    sha256: string;
    regions: ManifestRegion[];
  }[];
}

async function loadManifest(): Promise<ReferenceManifest> {
  return JSON.parse(
    await readFile(join(DESIGN_DIR, "reference-manifest.json"), "utf8"),
  ) as ReferenceManifest;
}

function manifestRegions(manifest: ReferenceManifest, file: string): ManifestRegion[] {
  const image = manifest.images.find((entry) => entry.file === file);
  if (!image) throw new Error(`no manifest entry for ${file}`);
  return image.regions;
}

function manifestRegion(manifest: ReferenceManifest, file: string, id: string): ManifestRegion {
  const region = manifestRegions(manifest, file).find((r) => r.id === id);
  if (!region) throw new Error(`no manifest region ${file}#${id}`);
  return region;
}

// ---- region definitions ---------------------------------------------------

interface LiveRegionDef {
  /** DOM selectors whose union is the live region rect; empty = absent. */
  selectors: string[];
  /** Selectors whose union is sampled for the surface median (default: the
   *  whole region rect). */
  sampleSelectors?: string[];
  deferral?: { change: string; gap: string; ownsSurface?: boolean };
}

const PANE_DEFS = (side: "left" | "right"): Record<string, LiveRegionDef> => ({
  [`${side}-tabs`]: {
    selectors: [`nav.tabstrip[aria-label="${side} pane tabs"]`],
    deferral: {
      change: "workspace-pane-redesign",
      gap: "one directory tab only; no new-tab control, second tab or Active-pane label yet",
    },
  },
  [`${side}-path-filter`]: {
    selectors: [
      `.pane[data-side="${side}"] .panel__chrome`,
      `[data-testid="pane-${side}-capacity"]`,
      `.pane[data-side="${side}"] .panel__filter`,
    ],
    // The capacity strip is raised chrome sitting between the two base
    // strips; the reference's strip surface is the listing surface, so the
    // surface sample comes from the chrome strip alone.
    sampleSelectors: [`.pane[data-side="${side}"] .panel__chrome`],
    deferral: {
      change: "workspace-pane-redesign",
      gap: "capacity strip sits above the filter strip at the pane top instead of once in the footer; filter is its own strip",
    },
  },
  [`${side}-columns`]: {
    selectors: [`.pane[data-side="${side}"] .panel__sort`],
  },
  [`${side}-ordinary-row`]: {
    selectors: [`[data-testid="pane-${side}-rows"] .row:nth-of-type(2)`],
  },
  [`${side}-footer`]: {
    selectors: [`[data-testid="pane-${side}-capacity"]`],
    deferral: {
      change: "workspace-pane-redesign",
      gap: "no pane footer exists; the capacity strip is at the pane top and there is no per-pane selection summary",
    },
  },
});

/** Manifest workspace region id → live DOM, shared by both themes. Regions
 *  absent from `selectors` have no live counterpart and are deferred with
 *  the recorded gap. */
const WORKSPACE_DEFS: Record<string, LiveRegionDef> = {
  toolbar: {
    selectors: [],
    deferral: {
      change: "workspace-shell-redesign",
      gap: "no toolbar strip exists in the render; the reference's is 1508x58 (manifest bounds)",
    },
  },
  ...PANE_DEFS("left"),
  ...PANE_DEFS("right"),
  "left-cursor-row": {
    selectors: ['.pane[data-side="left"] .row.row--cursor'],
  },
  "left-selected-row": {
    selectors: ['.pane[data-side="left"] .row.row--selected'],
  },
  splitter: {
    selectors: ['[data-testid="pane-separator"]'],
    deferral: {
      change: "workspace-pane-redesign",
      gap: "splitter width and tone are pane-composition geometry (reference strip is 9px, near-surface)",
      ownsSurface: true,
    },
  },
  activity: {
    selectors: ['[data-testid="global-activity-row"]'],
  },
  shortcuts: {
    selectors: [".fnbar"],
    deferral: {
      change: "workspace-shell-redesign",
      gap: "fn bar held at --text-sm (14px) with full registry labels; the reference's short labels at the 16px chrome step are workspace-shell-redesign's (see base.css .fnbar)",
    },
  },
};

/** appearance-settings.png region id → live DOM in the settings overlay. */
const APPEARANCE_DEFS: Record<string, LiveRegionDef> = {
  dialog: {
    selectors: [".shell-overlay"],
    deferral: {
      change: "workspace-settings-redesign",
      gap: "dialog size and interior layout are the settings redesign's; the surface, radius and shadow are the foundation's",
    },
  },
  backdrop: {
    // No DOM element: sampled from pixels over the left tab strip (raised
    // chrome), outside the dialog — the same surface the manifest's backdrop
    // probe sits over.
    selectors: [],
  },
  sidebar: {
    selectors: [".shell-overlay__list"],
    deferral: {
      change: "workspace-settings-redesign",
      gap: "no sunken sidebar panel yet; the section list sits on the dialog surface",
      ownsSurface: true,
    },
  },
  search: {
    selectors: [],
    deferral: {
      change: "workspace-settings-redesign",
      gap: "no settings search input exists",
    },
  },
  navigation: {
    selectors: [".shell-overlay__list .shell-overlay__row--active"],
    deferral: {
      change: "workspace-settings-redesign",
      gap: "the reference's selected nav row is action blue; the current active row treatment is the list highlight",
      ownsSurface: true,
    },
  },
  "heading-copy": {
    selectors: [".shell-overlay__header"],
    deferral: {
      change: "workspace-settings-redesign",
      gap: 'copy reads "Appearance, keymap, tools, and general behavior." instead of the reference heading/helper',
    },
  },
  "theme-daylight": {
    selectors: ['[data-testid="appearance-theme-light"]'],
    deferral: {
      change: "workspace-settings-redesign",
      gap: "text list row, not the reference's visual theme tile",
      ownsSurface: true,
    },
  },
  "theme-night": {
    selectors: ['[data-testid="appearance-theme-night-helm"]'],
    deferral: {
      change: "workspace-settings-redesign",
      gap: "text list row, not the reference's visual theme tile",
      ownsSurface: true,
    },
  },
  "theme-system": {
    selectors: ['[data-testid="appearance-theme-system"]'],
    deferral: {
      change: "workspace-settings-redesign",
      gap: "text list row, not the reference's visual theme tile",
      ownsSurface: true,
    },
  },
  density: {
    selectors: ['[data-testid="appearance-density-list"]'],
    deferral: {
      change: "workspace-settings-redesign",
      gap: "option list, not the reference's segmented control",
      ownsSurface: true,
    },
  },
  "density-control": {
    selectors: ['[data-testid="appearance-density-default"]'],
    deferral: {
      change: "workspace-settings-redesign",
      gap: "option list row, not the reference's segmented control",
      ownsSurface: true,
    },
  },
  icons: {
    selectors: ['[data-testid="appearance-icon-size-list"]'],
    deferral: {
      change: "workspace-settings-redesign",
      gap: "option list, not the reference's segmented control",
      ownsSurface: true,
    },
  },
  "icon-control": {
    selectors: ['[data-testid="appearance-icon-size-medium"]'],
    deferral: {
      change: "workspace-settings-redesign",
      gap: "option list row, not the reference's segmented control",
      ownsSurface: true,
    },
  },
  "sample-listing": {
    selectors: [],
    deferral: {
      change: "workspace-settings-redesign",
      gap: "no live sample listing exists in the dialog",
    },
  },
  "sample-cursor": {
    selectors: [],
    deferral: {
      change: "workspace-settings-redesign",
      gap: "no live sample listing exists in the dialog",
    },
  },
  "sample-selected": {
    selectors: [],
    deferral: {
      change: "workspace-settings-redesign",
      gap: "no live sample listing exists in the dialog",
    },
  },
  footer: {
    selectors: [".shell-overlay__actions"],
    deferral: {
      change: "workspace-settings-redesign",
      gap: 'no "Changes apply immediately" line; a single Close button instead of Done',
    },
  },
  done: {
    selectors: [".shell-overlay__actions .shell-overlay__btn"],
    deferral: {
      change: "workspace-settings-redesign",
      gap: "unfilled Close button; the reference's primary blue Done is the settings redesign's",
      ownsSurface: true,
    },
  },
};

// ---- gather scripts -------------------------------------------------------

interface GatheredState {
  viewport: [number, number];
  dpr: number;
  theme: string | null;
  density: string;
  iconSize: string;
  rowHeightToken: string;
  activePane: string | null;
  documentOverflow: { clientWidth: number; scrollWidth: number };
  tokens: Record<string, string>;
  regions: Record<string, [number, number, number, number] | null>;
  regionSamples: Record<string, [number, number, number, number] | null>;
  panes: Record<
    string,
    {
      cursor: string | null;
      selected: string[];
      rows: { label: string | null; y: number; height: number; classes: string }[];
    }
  >;
}

function gatherScript(defs: Record<string, LiveRegionDef>): string {
  const selectors = Object.fromEntries(
    Object.entries(defs).map(([id, def]) => [id, def.selectors]),
  );
  const samples = Object.fromEntries(
    Object.entries(defs)
      .filter(([, def]) => def.sampleSelectors)
      .map(([id, def]) => [id, def.sampleSelectors]),
  );
  const tokenNames = [
    "surface-base",
    "surface-raised",
    "surface-sunken",
    "surface-chrome",
    "text-primary",
    "text-secondary",
    "selection-bg",
    "selection-text",
    "selection-bg-inactive",
    "cursor-outline",
    "cursor-outline-inactive",
    "action",
    "action-ink",
    "danger",
    "accent",
    "accent-edge",
    "row-divider",
    "border-subtle",
    "border-strong",
  ];
  return `(() => {
    const regionSelectors = ${JSON.stringify(selectors)};
    const sampleSelectors = ${JSON.stringify(samples)};
    const tokenNames = ${JSON.stringify(tokenNames)};
    const unionRect = (selectors) => {
      const rects = (selectors ?? []).flatMap((s) => [...document.querySelectorAll(s)])
        .map((el) => el.getBoundingClientRect())
        .filter((r) => r.width > 0 && r.height > 0);
      if (rects.length === 0) return null;
      const x0 = Math.min(...rects.map((r) => r.x));
      const y0 = Math.min(...rects.map((r) => r.y));
      const x1 = Math.max(...rects.map((r) => r.x + r.width));
      const y1 = Math.max(...rects.map((r) => r.y + r.height));
      return [x0, y0, x1 - x0, y1 - y0];
    };
    const regions = {};
    const regionSamples = {};
    for (const [id, sel] of Object.entries(regionSelectors)) regions[id] = unionRect(sel);
    for (const [id, sel] of Object.entries(sampleSelectors)) regionSamples[id] = unionRect(sel);
    // Resolve the custom properties through the real cascade: a probe element
    // is attached, measured and removed inside this one synchronous script —
    // no paint can observe it and no product DOM text is touched.
    const probe = document.createElement("div");
    document.body.appendChild(probe);
    const tokens = {};
    for (const name of tokenNames) {
      probe.style.color = "var(--" + name + ")";
      tokens[name] = getComputedStyle(probe).color;
    }
    probe.remove();
    const paneState = (side) => {
      const rows = [...document.querySelectorAll('[data-testid="pane-' + side + '-rows"] .row')];
      return {
        cursor: rows.find((r) => r.classList.contains("row--cursor"))?.getAttribute("aria-label") ?? null,
        selected: rows.filter((r) => r.classList.contains("row--selected")).map((r) => r.getAttribute("aria-label")),
        rows: rows.map((r) => {
          const rr = r.getBoundingClientRect();
          return { label: r.getAttribute("aria-label"), y: rr.y, height: rr.height, classes: r.className };
        }),
      };
    };
    return {
      viewport: [innerWidth, innerHeight],
      dpr: devicePixelRatio,
      theme: document.documentElement.getAttribute("data-theme"),
      density: document.documentElement.getAttribute("data-density") ?? "default",
      iconSize: document.documentElement.getAttribute("data-icon-size") ?? "medium",
      rowHeightToken: getComputedStyle(document.documentElement).getPropertyValue("--row-height").trim(),
      activePane: document.querySelector('.pane[data-active="true"]')?.getAttribute("data-side") ?? null,
      documentOverflow: {
        clientWidth: document.documentElement.clientWidth,
        scrollWidth: document.documentElement.scrollWidth,
      },
      tokens,
      regions,
      regionSamples,
      panes: { left: paneState("left"), right: paneState("right") },
    };
  })()`;
}

const OVERLAY_PROPS_SCRIPT = `(() => {
  const overlay = document.querySelector(".shell-overlay");
  if (!overlay) return null;
  const cs = getComputedStyle(overlay);
  const r = overlay.getBoundingClientRect();
  return {
    rect: [r.x, r.y, r.width, r.height],
    borderRadius: cs.borderRadius,
    boxShadow: cs.boxShadow,
    background: cs.backgroundColor,
  };
})()`;

// ---- evidence model ---------------------------------------------------------

interface RegionReading {
  manifestImage: string | null;
  manifestBounds: [number, number, number, number] | null;
  liveRect: [number, number, number, number] | null;
  surface: {
    live: [number, number, number] | null;
    reference: [number, number, number] | null;
    delta: [number, number, number] | null;
  };
  ink: {
    threshold: string | null;
    reference: unknown;
    live: unknown;
  };
  pitch: { live: number[]; expected: number } | null;
  captures: { render: string | null; reference: string | null; sideBySide: string | null };
  verdict: RegionVerdict;
}

interface RegionsFile {
  status: string;
  surfaceTolerance: number;
  themes: Record<
    string,
    {
      captures: Record<string, string>;
      regions: Record<string, RegionReading>;
      states?: Record<string, unknown>;
    }
  >;
  densities: Record<
    string,
    { expectedPitch: number; livePitches: number[]; capture: string; verdict: RegionVerdict }
  >;
  overflow: Record<string, { measured: unknown; verdict: RegionVerdict }>;
}

const regionsFile: RegionsFile = {
  status:
    "foundation region evidence (task 4.3): per-region reference/render crops with surface, ink, pitch and geometry readings; verdicts match | corrected | deferred:<change> | supplemental; no fail verdict is acceptable",
  surfaceTolerance: SURFACE_TOLERANCE,
  themes: {},
  densities: {},
  overflow: {},
};

async function flushRegions(): Promise<void> {
  // Playwright restarts the worker (fresh module state) after a failed test;
  // merge with whatever an earlier worker already wrote so evidence
  // accumulates on disk instead of being clobbered. In-memory (this run's)
  // readings always win over disk.
  let existing: RegionsFile | null = null;
  try {
    existing = JSON.parse(await readFile(join(FOUNDATION_DIR, "regions.json"), "utf8"));
  } catch {
    // first write
  }
  if (existing) {
    for (const [theme, entry] of Object.entries(existing.themes)) {
      const current = (regionsFile.themes[theme] ??= { captures: {}, regions: {} });
      for (const [capture, value] of Object.entries(entry.captures)) {
        current.captures[capture] ??= value;
      }
      for (const [id, reading] of Object.entries(entry.regions)) {
        current.regions[id] ??= reading;
      }
      current.states = { ...(entry.states ?? {}), ...(current.states ?? {}) };
    }
    for (const [density, entry] of Object.entries(existing.densities)) {
      regionsFile.densities[density] ??= entry;
    }
    for (const [size, entry] of Object.entries(existing.overflow)) {
      regionsFile.overflow[size] ??= entry;
    }
  }
  await writeEvidenceJson("foundation/regions.json", regionsFile);
}

// ---- reference images -------------------------------------------------------

const referenceImages = new Map<string, RgbaImage>();
let manifest: ReferenceManifest;

async function referenceImage(file: string): Promise<RgbaImage> {
  let image = referenceImages.get(file);
  if (!image) {
    image = await decodePng(join(DESIGN_DIR, file));
    referenceImages.set(file, image);
  }
  return image;
}

/** The reference's own text ink median for a region, measured from the
 *  reference raster with the manifest's recorded threshold rule. */
async function referenceInkMedian(
  file: string,
  id: string,
): Promise<[number, number, number]> {
  const region = manifestRegion(manifest, file, id);
  const measurement = region.textInkMeasurement;
  if (!measurement) throw new Error(`${file}#${id} has no ink measurement`);
  const image = await referenceImage(file);
  const crop = cropRegion(image, roundBounds(measurement.bounds));
  const stats = inkStats(crop, parseInkThreshold(measurement.threshold));
  if (!stats) throw new Error(`${file}#${id} ink probe found no ink`);
  return stats.medianRgb;
}

// ---- region recording -------------------------------------------------------

async function recordRegions(args: {
  themeKey: "daylight" | "night";
  manifestFile: string | null;
  capturePath: string;
  captureRel: string;
  rects: Record<string, [number, number, number, number] | null>;
  samples: Record<string, [number, number, number, number] | null>;
  defs: Record<string, LiveRegionDef>;
  keyPrefix?: string;
  /** Restrict recording to these manifest ids (state-specific captures). */
  only?: string[];
  supplementalReason?: string;
}): Promise<void> {
  const prefix = args.keyPrefix ?? "";
  const render = await decodePng(args.capturePath);
  const reference = args.manifestFile ? await referenceImage(args.manifestFile) : null;
  const theme = (regionsFile.themes[args.themeKey] ??= { captures: {}, regions: {} });
  theme.captures[args.captureRel] = args.captureRel;

  let ids = args.manifestFile
    ? manifestRegions(manifest, args.manifestFile).map((r) => r.id)
    : Object.keys(args.defs);
  if (args.only) ids = ids.filter((id) => args.only!.includes(id));
  for (const id of ids) {
    const def = args.defs[id] ?? { selectors: [] };
    const key = prefix + id;
    const manifestReg = args.manifestFile
      ? manifestRegion(manifest, args.manifestFile, id)
      : null;
    const liveRaw = args.rects[id] ?? null;
    const liveRect = liveRaw ? roundBounds(liveRaw) : null;

    // Skip regions that simply are not in this state (e.g. no selection yet)
    // and carry no deferral — another state records them.
    if (liveRect === null && !def.deferral && !args.supplementalReason) continue;

    const dir = join("foundation", args.themeKey);
    const base = `${dir}/${evidenceFileSlug(key)}`;
    let renderCropPath: string | null = null;
    let sideBySidePath: string | null = null;
    let liveSurface: [number, number, number] | null = null;

    let referenceCrop: RgbaImage | null = null;
    if (reference && manifestReg) {
      referenceCrop = cropRegion(reference, roundBounds(manifestReg.bounds));
      await encodePng(referenceCrop, join(EVIDENCE_DIR, `${base}-reference.png`));
    }

    if (liveRect) {
      const renderCrop = cropRegion(render, liveRect);
      renderCropPath = `${base}-render.png`;
      await encodePng(renderCrop, join(EVIDENCE_DIR, renderCropPath));
      if (referenceCrop) {
        sideBySidePath = `${base}-side-by-side.png`;
        await encodePng(sideBySide(renderCrop, referenceCrop), join(EVIDENCE_DIR, sideBySidePath));
      }
      const sampleRaw = args.samples[id] ?? liveRaw;
      const sampleRect = sampleRaw ? roundBounds(sampleRaw) : liveRect;
      liveSurface = sampleStats(cropRegion(render, sampleRect)).medianRgb;
    }

    const referenceSurface = manifestReg ? manifestReg.surfaceSample.medianRgb : null;
    const delta =
      liveSurface && referenceSurface ? channelDelta(liveSurface, referenceSurface) : null;

    const inkMeasurement = manifestReg?.textInkMeasurement ?? null;
    let referenceInk: unknown = null;
    let liveInk: unknown = null;
    if (inkMeasurement && reference) {
      const rule = parseInkThreshold(inkMeasurement.threshold);
      referenceInk = inkStats(cropRegion(reference, roundBounds(inkMeasurement.bounds)), rule);
      if (liveRect) {
        liveInk = inkStats(cropRegion(render, liveRect), rule);
      }
    }

    const verdict = verdictForRegion({
      surfaceDelta: delta,
      tolerance: SURFACE_TOLERANCE,
      pitch: null,
      deferral: def.deferral ?? null,
      correction: null,
      supplemental: args.supplementalReason ?? null,
    });

    theme.regions[key] = {
      manifestImage: args.manifestFile,
      manifestBounds: manifestReg ? manifestReg.bounds : null,
      liveRect: liveRect ? [liveRect.x, liveRect.y, liveRect.width, liveRect.height] : null,
      surface: { live: liveSurface, reference: referenceSurface, delta },
      ink: {
        threshold: inkMeasurement?.threshold ?? null,
        reference: referenceInk,
        live: liveInk,
      },
      pitch: null,
      captures: {
        render: renderCropPath,
        reference: referenceCrop ? `${base}-reference.png` : null,
        sideBySide: sideBySidePath,
      },
      verdict,
    };
  }
}

/** The rows block is not a manifest region: its reference crop is derived in
 *  code from the manifest's row bounds extended to four approved-grid rows,
 *  and its verdict is gated on the exact row pitch. */
async function recordRowsBlock(args: {
  themeKey: "daylight" | "night";
  manifestFile: string;
  side: "left" | "right";
  capturePath: string;
  rowsTop: number;
  rowsLeft: number;
  rowsWidth: number;
  diffs: number[];
  expectedPitch: number;
}): Promise<void> {
  const theme = regionsFile.themes[args.themeKey]!;
  const id = `${args.side}-rows-block`;
  const render = await decodePng(args.capturePath);
  const reference = await referenceImage(args.manifestFile);
  const ordinary = manifestRegion(manifest, args.manifestFile, `${args.side}-ordinary-row`);

  const height = args.expectedPitch * 4;
  const liveBounds = roundBounds([args.rowsLeft, args.rowsTop, args.rowsWidth, height]);
  const renderCrop = cropRegion(render, liveBounds);
  // Derived, not invented: the reference's ordinary-row origin extended to
  // four rows of the user-approved grid (the source pitches are normalized —
  // reference-manifest.json mapping).
  const referenceBounds = roundBounds([
    ordinary.bounds[0],
    ordinary.bounds[1],
    ordinary.bounds[2],
    height,
  ]);
  const referenceCrop = cropRegion(reference, referenceBounds);

  const base = join("foundation", args.themeKey, evidenceFileSlug(id));
  await encodePng(renderCrop, join(EVIDENCE_DIR, `${base}-render.png`));
  await encodePng(referenceCrop, join(EVIDENCE_DIR, `${base}-reference.png`));
  await encodePng(sideBySide(renderCrop, referenceCrop), join(EVIDENCE_DIR, `${base}-side-by-side.png`));

  const liveSurface = sampleStats(renderCrop).medianRgb;
  const delta = channelDelta(liveSurface, ordinary.surfaceSample.medianRgb);
  const verdict = verdictForRegion({
    surfaceDelta: delta,
    tolerance: SURFACE_TOLERANCE,
    pitch: { live: args.diffs.every((d) => d === args.expectedPitch) ? args.expectedPitch : args.diffs[0]!, expected: args.expectedPitch },
    deferral: null,
    correction: null,
    supplemental: null,
  });
  theme.regions[id] = {
    manifestImage: args.manifestFile,
    manifestBounds: [referenceBounds.x, referenceBounds.y, referenceBounds.width, referenceBounds.height],
    liveRect: [liveBounds.x, liveBounds.y, liveBounds.width, liveBounds.height],
    surface: { live: liveSurface, reference: ordinary.surfaceSample.medianRgb, delta },
    ink: { threshold: null, reference: null, live: null },
    pitch: { live: args.diffs, expected: args.expectedPitch },
    captures: {
      render: `${base}-render.png`,
      reference: `${base}-reference.png`,
      sideBySide: `${base}-side-by-side.png`,
    },
    verdict,
  };
}

// ---- shared live state ------------------------------------------------------

let desktop: RunningDesktop | undefined;
let fixture: VisualReferenceFixture | undefined;
let tokensCss: string;

function assertRowsAtPitch(state: GatheredState, expected: number): number[] {
  expect(state.rowHeightToken).toBe(`${expected}px`);
  const diffs: number[] = [];
  for (const side of ["left", "right"]) {
    const rows = state.panes[side]!.rows;
    expect(rows.length, `${side} pane shows no rows`).toBeGreaterThan(4);
    for (const row of rows) {
      expect(row.height, `${side} row ${row.label} is ${row.height}px, not ${expected}px`).toBe(
        expected,
      );
    }
    for (let i = 1; i < rows.length; i += 1) {
      diffs.push(rows[i]!.y - rows[i - 1]!.y);
    }
  }
  for (const diff of diffs) {
    expect(diff, `row pitch ${diff}px is not the approved ${expected}px`).toBe(expected);
  }
  return diffs;
}

/** Assert a resolved token lands within tolerance of a measured median. */
function expectTokenNear(
  tokens: Record<string, string>,
  role: string,
  expected: [number, number, number],
  tolerance: number,
  provenance: string,
): void {
  const resolved = tokens[role];
  expect(resolved, `--${role} did not resolve`).toBeTruthy();
  const rendered = parseCssColor(resolved!);
  const delta = channelDelta(rendered, expected);
  expect(
    Math.max(...delta),
    `--${role} resolves to ${rendered.join(",")} but ${provenance} measures ${expected.join(",")}`,
  ).toBeLessThanOrEqual(tolerance);
}

/** The live cascade must resolve to exactly the value tokens.css declares
 *  (allowing oklch round-trip rounding). Used where the measurement pin for
 *  the role lives in refreshTokens.test.ts. */
function expectDeclaredRole(
  tokens: Record<string, string>,
  declared: Record<string, string>,
  role: string,
): void {
  const declaredValue = declared[role];
  expect(declaredValue, `tokens.css does not declare --${role}`).toBeTruthy();
  expectTokenNear(tokens, role, parseCssColor(declaredValue!), TOKEN_ROUNDTRIP, "tokens.css");
}

/** Corrected roles: the live value must be the one tokens.css declares, and
 *  the declared value must clear the contrast floor on its surfaces. */
function expectCorrectedRole(
  tokens: Record<string, string>,
  declared: Record<string, string>,
  role: string,
  floor: number,
  surfaces: string[],
): void {
  const declaredValue = declared[role];
  expect(declaredValue, `tokens.css does not declare --${role}`).toBeTruthy();
  expectTokenNear(tokens, role, parseCssColor(declaredValue!), TOKEN_ROUNDTRIP, "tokens.css");
  const rendered = parseCssColor(tokens[role]!);
  for (const surface of surfaces) {
    const ratio = contrastRatio(rendered, parseCssColor(tokens[surface]!));
    expect(ratio, `--${role} on --${surface} is ${ratio.toFixed(2)}:1, under ${floor}:1`).toBeGreaterThanOrEqual(floor);
  }
}

interface PalettePage {
  keyboard: { press(key: string): Promise<void>; type(text: string): Promise<void> };
  locator(selector: string, options?: { hasText: string }): unknown;
}

/** The active-pane edge border animates (`border-color` over --motion-med on
 *  .panel__chrome); a capture taken right after an active-pane switch can
 *  catch it mid-flight. Poll the computed color until it settles. */
async function waitForPaneEdgeSettled(page: { evaluate: (script: string) => Promise<unknown> }) {
  let previous: string | undefined;
  await expect(async () => {
    const current = String(
      await page.evaluate(
        `getComputedStyle(document.querySelector('.pane[data-side="left"] .panel__chrome')).borderBottomColor`,
      ),
    );
    const before = previous;
    previous = current;
    expect(before, "pane edge border-color is still transitioning").toBe(current);
  }).toPass({ timeout: 5_000, intervals: [200, 400] });
}

async function openSettings(page: PalettePage): Promise<void> {
  await page.keyboard.press("Control+P");
  await expect(page.locator(".shell-overlay__filter")).toBeVisible({ timeout: 15_000 });
  await page.keyboard.type("Open Settings");
  await expect(
    page.locator('.shell-overlay__row--active', { hasText: "Open Settings" }),
  ).toBeVisible();
  await page.keyboard.press("Enter");
  await expect(page.locator('[data-testid="appearance-theme-list"]')).toBeVisible({
    timeout: 15_000,
  });
}

async function closeSettings(page: PalettePage): Promise<void> {
  await page.keyboard.press("Escape");
  await expect(page.locator('[data-testid="appearance-theme-list"]')).toBeHidden({
    timeout: 15_000,
  });
}

test.beforeAll(async () => {
  manifest = await loadManifest();
  tokensCss = await readFile(TOKENS_CSS_PATH, "utf8");
  await mkdir(join(FOUNDATION_DIR, "daylight"), { recursive: true });
  await mkdir(join(FOUNDATION_DIR, "night"), { recursive: true });
  fixture = await createVisualReferenceFixture({ theme: "light", isolationDir: FIXED_ISOLATION });
  desktop = await startDesktopWithFixture(fixture, 60_000, CHILD_ENV);
});

test.afterAll(async () => {
  await flushRegions();
  if (desktop) {
    await stopDesktop(desktop.process);
    // The fixed isolation dir is wiped at the next run's fixture creation.
  }
});

test.describe("foundation region evidence", () => {
  test.use({ mode: "tauri" });

  test("pins the Daylight base state, verifies the binary, and records Daylight region evidence", async ({
    tauriPage,
  }) => {
    test.setTimeout(240_000);
    if (!desktop || !fixture) throw new Error("desktop did not start");

    const page = await tauriPage.waitForWindow((w) => w.label === "main" || w.visible, {
      timeout: 30_000,
    });
    await page.waitForSelector('[data-testid="pane-left"]', 30_000);

    // Pin navigation through real product input: project on the left, backup
    // on the right, cursor on the first project row, no selection.
    const leftRow = (name: string) =>
      page.getByTestId("pane-left-rows").locator(`.row[aria-label=${JSON.stringify(name)}]`).first();
    const rightRow = (name: string) =>
      page.getByTestId("pane-right-rows").locator(`.row[aria-label=${JSON.stringify(name)}]`).first();

    await leftRow("project").click();
    await expect(leftRow("project")).toHaveClass(/row--cursor/, { timeout: 10_000 });
    await leftRow("project").dblclick();
    await expect(page.getByTestId("pane-left-breadcrumbs")).toContainText("project", {
      timeout: 10_000,
    });
    await expect(page.getByTestId("pane-left-rows").locator(".row")).toHaveCount(
      fixture.projectEntries.length,
      { timeout: 15_000 },
    );
    await rightRow("backup").click();
    await expect(rightRow("backup")).toHaveClass(/row--cursor/, { timeout: 10_000 });
    await rightRow("backup").dblclick();
    await expect(page.getByTestId("pane-right-breadcrumbs")).toContainText("backup", {
      timeout: 10_000,
    });
    await expect(page.getByTestId("pane-right-rows").locator(".row")).toHaveCount(
      fixture.backupEntries.length,
      { timeout: 15_000 },
    );
    const firstProjectRow = leftRow(fixture.projectEntries[0]!.name);
    await firstProjectRow.click();
    await expect(firstProjectRow).toHaveClass(/row--cursor/, { timeout: 10_000 });
    await expect(page.locator('.pane[data-side="left"][data-active="true"]')).toBeVisible({
      timeout: 10_000,
    });
    await waitForIconsSettled(page);

    const state = (await page.evaluate(gatherScript(WORKSPACE_DEFS))) as GatheredState;

    // --- pinned state -----------------------------------------------------
    expect(state.theme).toBe("light");
    expect(state.density).toBe("default");
    expect(state.iconSize).toBe("medium");
    expect(state.activePane).toBe("left");
    expect(state.panes.left.cursor).toBe(fixture.projectEntries[0]!.name);
    expect(state.panes.right.cursor).toBe(fixture.backupEntries[0]!.name);
    expect(state.panes.left.selected).toEqual([]);
    expect(state.panes.right.selected).toEqual([]);
    expect(state.panes.left.rows.map((r) => r.label)).toEqual(fixture.projectEntries.map((e) => e.name));
    expect(state.viewport).toEqual([1280, 800]);
    expect(state.dpr).toBe(1);

    const defaultPitch = manifest.mapping.densityCssPx.default;
    const diffs = assertRowsAtPitch(state, defaultPitch);

    // --- token measurements against the manifest (Daylight) ---------------
    expectTokenNear(
      state.tokens,
      "surface-base",
      manifestRegion(manifest, "daylight-workspace.png", "left-ordinary-row").surfaceSample.medianRgb,
      SURFACE_TOLERANCE,
      "the reference listing",
    );
    expectTokenNear(
      state.tokens,
      "surface-raised",
      manifestRegion(manifest, "daylight-workspace.png", "toolbar").surfaceSample.medianRgb,
      SURFACE_TOLERANCE,
      "the reference toolbar",
    );
    expectTokenNear(
      state.tokens,
      "selection-bg",
      manifestRegion(manifest, "daylight-workspace.png", "left-selected-row").surfaceSample.medianRgb,
      SURFACE_TOLERANCE,
      "the reference selected rows",
    );
    expectTokenNear(
      state.tokens,
      "action",
      manifestRegion(manifest, "appearance-settings.png", "done").surfaceSample.medianRgb,
      SURFACE_TOLERANCE,
      "the reference Done button",
    );
    expectTokenNear(
      state.tokens,
      "text-primary",
      await referenceInkMedian("daylight-workspace.png", "left-ordinary-row"),
      SURFACE_TOLERANCE,
      "the reference row-name ink",
    );
    // Corrected roles: asserted against the values tokens.css declares and
    // their contrast floors, not the raw measurement.
    const light = cssDeclarations(tokensCss, ':root[data-theme="light"]');
    expectCorrectedRole(state.tokens, light, "cursor-outline", 3, ["surface-base", "surface-raised"]);
    expectCorrectedRole(state.tokens, light, "accent", 4.5, ["surface-base", "surface-raised", "surface-sunken"]);
    expectCorrectedRole(state.tokens, light, "accent-edge", 3, ["surface-base", "surface-raised"]);
    expectCorrectedRole(state.tokens, light, "danger", 4.5, ["surface-base", "surface-raised", "surface-sunken"]);

    // --- no document-level horizontal overflow at the pinned size ---------
    expect(
      state.documentOverflow.scrollWidth,
      `document scrollWidth ${state.documentOverflow.scrollWidth} exceeds clientWidth ${state.documentOverflow.clientWidth} at 1280x800`,
    ).toBeLessThanOrEqual(state.documentOverflow.clientWidth);
    regionsFile.overflow["1280x800"] = {
      measured: state.documentOverflow,
      verdict: { kind: "match", reason: "no document-level horizontal overflow at 1280x800" },
    };

    // --- the binary under test embeds the current frontend ----------------
    const assetCheck = await verifyBinaryFrontendAssets(desktop.binary);
    for (const asset of assetCheck.assets) {
      expect(
        asset.embeddedInBinary,
        `binary does not embed current ${asset.file} — rebuild helm-desktop after npm run build`,
      ).toBe(true);
    }

    // --- capture + region evidence ----------------------------------------
    const captureRel = "foundation/daylight/workspace-base.png";
    await page.screenshot({ path: join(EVIDENCE_DIR, captureRel), type: "png" });
    await recordRegions({
      themeKey: "daylight",
      manifestFile: "daylight-workspace.png",
      capturePath: join(EVIDENCE_DIR, captureRel),
      captureRel,
      rects: state.regions,
      samples: state.regionSamples,
      defs: WORKSPACE_DEFS,
    });
    for (const side of ["left", "right"] as const) {
      const rows = state.panes[side]!.rows;
      await recordRowsBlock({
        themeKey: "daylight",
        manifestFile: "daylight-workspace.png",
        side,
        capturePath: join(EVIDENCE_DIR, captureRel),
        rowsTop: rows[0]!.y,
        rowsLeft: state.regions[`${side}-ordinary-row`]![0],
        rowsWidth: state.regions[`${side}-ordinary-row`]![2],
        diffs: diffsFor(rows),
        expectedPitch: defaultPitch,
      });
    }
    regionsFile.densities.default = {
      expectedPitch: defaultPitch,
      livePitches: diffs,
      capture: captureRel,
      verdict: { kind: "match", reason: `default density rows at exactly ${defaultPitch}px` },
    };

    // --- environment record -------------------------------------------------
    const environment = await collectEnvironment({
      binaryPath: desktop.binary,
      purpose:
        "Foundation region evidence (task 4.3): real-webview captures of the pinned reference states.",
      childEnv: CHILD_ENV,
    });
    await writeEvidenceJson("foundation/environment.json", {
      ...environment,
      runtime: {
        cssViewport: state.viewport,
        dpr: state.dpr,
        theme: state.theme,
        density: state.density,
        iconSize: state.iconSize,
        rowHeightToken: state.rowHeightToken,
        activePane: state.activePane,
      },
      fixture: {
        isolation: fixture.isolation,
        projectEntries: fixture.projectEntries,
        backupEntries: fixture.backupEntries,
        settings: await readFile(fixture.settingsFile, "utf8"),
      },
      limitations: [
        "Linux/X11 WebKitGTK 2.52.6 only — no Windows/macOS capture is claimed.",
        "DPR 1 only — the harness has no 2x output-scale switch.",
        "1024x768 is reached by resizing the real window through the WM (wmctrl); the harness itself has no resize seam.",
        "System-theme resolution and the neutral Dark tile are not captured here; the reference's additional-themes disclosure is workspace-settings-redesign's.",
        "The fn bar is held at --text-sm because the shipped full-length labels overflow at 16px (see base.css .fnbar); the short labels are workspace-shell-redesign's.",
        "Host icon theme is Mint-Y-Sand: folder artwork is tan where the reference's is blue (enumerated correction 8) — icon box, scale and alignment are compared, glyph artwork is disclosed.",
      ],
    });

    await flushRegions();
  });

  test("captures Daylight cursor+selection and the inactive-pane state", async ({ tauriPage }) => {
    test.setTimeout(180_000);
    if (!desktop || !fixture) throw new Error("desktop did not start");
    const page = await tauriPage.waitForWindow((w) => w.label === "main" || w.visible, {
      timeout: 30_000,
    });

    // The reference shows the cursor on a file row (README.md) with two rows
    // selected (architecture.pdf, benchmarks.csv). Select via real Insert
    // toggles, then move the cursor onto README.md.
    const leftRow = (name: string) =>
      page.getByTestId("pane-left-rows").locator(`.row[aria-label=${JSON.stringify(name)}]`).first();
    await leftRow("architecture.pdf").click();
    await expect(leftRow("architecture.pdf")).toHaveClass(/row--cursor/, { timeout: 10_000 });
    await page.keyboard.press("Insert");
    await expect(leftRow("architecture.pdf")).toHaveClass(/row--selected/, { timeout: 10_000 });
    await expect(leftRow("benchmarks.csv")).toHaveClass(/row--cursor/, { timeout: 10_000 });
    await page.keyboard.press("Insert");
    await expect(leftRow("benchmarks.csv")).toHaveClass(/row--selected/, { timeout: 10_000 });
    for (let i = 0; i < 5; i += 1) await page.keyboard.press("ArrowDown");
    await expect(leftRow("README.md")).toHaveClass(/row--cursor/, { timeout: 10_000 });
    await waitForIconsSettled(page);

    const state = (await page.evaluate(gatherScript(WORKSPACE_DEFS))) as GatheredState;
    expect(state.panes.left.selected.sort()).toEqual(["architecture.pdf", "benchmarks.csv"]);
    expect(state.panes.left.cursor).toBe("README.md");

    // Cursor and selection are different channels: the selected fill is not
    // the cursor outline, and both classes are present in the DOM.
    expect(state.regions["left-selected-row"]).not.toBeNull();
    expect(state.regions["left-cursor-row"]).not.toBeNull();
    const selectionBg = parseCssColor(state.tokens["selection-bg"]!);
    const cursorOutline = parseCssColor(state.tokens["cursor-outline"]!);
    expect(
      Math.max(...channelDelta(selectionBg, cursorOutline)),
      "selected fill and cursor outline must be visually distinct",
    ).toBeGreaterThan(30);

    const captureRel = "foundation/daylight/workspace-selected.png";
    await page.screenshot({ path: join(EVIDENCE_DIR, captureRel), type: "png" });
    await recordRegions({
      themeKey: "daylight",
      manifestFile: "daylight-workspace.png",
      capturePath: join(EVIDENCE_DIR, captureRel),
      captureRel,
      rects: state.regions,
      samples: state.regionSamples,
      defs: WORKSPACE_DEFS,
      only: ["left-cursor-row", "left-selected-row"],
    });

    // Right pane active: the left cursor/selection drop to their inactive
    // roles — captured in both themes as the inactive-state evidence.
    const rightRow = (name: string) =>
      page.getByTestId("pane-right-rows").locator(`.row[aria-label=${JSON.stringify(name)}]`).first();
    await rightRow(fixture.backupEntries[0]!.name).click();
    await expect(page.locator('.pane[data-side="right"][data-active="true"]')).toBeVisible({
      timeout: 10_000,
    });
    const inactive = (await page.evaluate(`(() => {
      const cursor = document.querySelector('.pane[data-side="left"] .row.row--cursor');
      const selected = document.querySelector('.pane[data-side="left"] .row.row--selected');
      return {
        cursorOutline: cursor ? getComputedStyle(cursor).outlineColor : null,
        selectionBg: selected ? getComputedStyle(selected).backgroundColor : null,
      };
    })()`)) as { cursorOutline: string | null; selectionBg: string | null };
    expect(inactive.cursorOutline).not.toBeNull();
    expect(inactive.selectionBg).not.toBeNull();
    expect(
      Math.max(
        ...channelDelta(parseCssColor(inactive.cursorOutline!), parseCssColor(inactive.selectionBg!)),
      ),
      "inactive cursor outline and inactive selection fill must remain distinct",
    ).toBeGreaterThan(10);

    await waitForPaneEdgeSettled(page);
    const rightActiveRel = "foundation/daylight/workspace-right-active.png";
    await page.screenshot({ path: join(EVIDENCE_DIR, rightActiveRel), type: "png" });
    const theme = regionsFile.themes.daylight!;
    theme.states = {
      ...(theme.states ?? {}),
      "right-pane-active": {
        capture: rightActiveRel,
        activePane: "right",
        inactiveCursorOutline: inactive.cursorOutline,
        inactiveSelectionBg: inactive.selectionBg,
        note: "Left pane keeps its cursor (README.md) and two selected rows with the inactive roles while the right pane drives.",
      },
    };

    // Back to the left pane so the dialog opens over the reference state.
    await leftRow("README.md").click();
    await expect(page.locator('.pane[data-side="left"][data-active="true"]')).toBeVisible({
      timeout: 10_000,
    });

    await flushRegions();
  });

  test("captures the Appearance dialog in Daylight with per-region evidence", async ({
    tauriPage,
  }) => {
    test.setTimeout(180_000);
    if (!desktop || !fixture) throw new Error("desktop did not start");
    const page = await tauriPage.waitForWindow((w) => w.label === "main" || w.visible, {
      timeout: 30_000,
    });

    await openSettings(page);
    // Wait out the 200ms entrance animation: the capture must be the settled
    // dialog, so poll until two consecutive geometry reads are identical.
    let previousProps: string | undefined;
    await expect(async () => {
      const current = JSON.stringify(await page.evaluate(OVERLAY_PROPS_SCRIPT));
      const before = previousProps;
      previousProps = current;
      expect(before, "dialog geometry is still moving").toBe(current);
    }).toPass({ timeout: 10_000, intervals: [300, 600] });

    const overlayProps = (await page.evaluate(OVERLAY_PROPS_SCRIPT)) as {
      rect: [number, number, number, number];
      borderRadius: string;
      boxShadow: string;
    } | null;
    expect(overlayProps).not.toBeNull();
    expect(overlayProps!.borderRadius).toBe("10px");
    expect(overlayProps!.boxShadow).not.toBe("none");

    const state = (await page.evaluate(gatherScript(APPEARANCE_DEFS))) as GatheredState;

    // The backdrop has no DOM element: sample the pixels over the left tab
    // strip (raised chrome), outside the dialog — the same surface the
    // manifest's backdrop probe sits over.
    const tabs = (await page.evaluate(`(() => {
      const el = document.querySelector('nav.tabstrip[aria-label="left pane tabs"]');
      if (!el) return null;
      const r = el.getBoundingClientRect();
      return [r.x, r.y, r.width, r.height];
    })()`)) as [number, number, number, number] | null;
    expect(tabs).not.toBeNull();
    const dialogX = overlayProps!.rect[0];
    const sampleX = Math.min(tabs![0] + 220, dialogX - 80);
    expect(sampleX, "backdrop sample box must land outside the dialog").toBeGreaterThan(tabs![0]);
    const rects = { ...state.regions, backdrop: [0, 0, ...state.viewport] as [number, number, number, number] };
    const samples = {
      ...state.regionSamples,
      backdrop: [sampleX, tabs![1] + 6, 60, 20] as [number, number, number, number],
    };

    const captureRel = "foundation/daylight/appearance.png";
    await page.screenshot({ path: join(EVIDENCE_DIR, captureRel), type: "png" });
    await recordRegions({
      themeKey: "daylight",
      manifestFile: "appearance-settings.png",
      capturePath: join(EVIDENCE_DIR, captureRel),
      captureRel,
      rects,
      samples,
      defs: APPEARANCE_DEFS,
      keyPrefix: "appearance:",
    });

    await flushRegions();
  });

  test("switches to Night Helm through the real tile and records Night evidence", async ({
    tauriPage,
  }) => {
    test.setTimeout(240_000);
    if (!desktop || !fixture) throw new Error("desktop did not start");
    const page = await tauriPage.waitForWindow((w) => w.label === "main" || w.visible, {
      timeout: 30_000,
    });

    // The dialog is still open from the Daylight appearance capture.
    await page.locator('[data-testid="appearance-theme-night-helm"]').click();
    await expect(async () => {
      expect(await page.getAttribute("html", "data-theme")).toBe("night-helm");
    }).toPass({ timeout: 15_000 });
    expect(await readFile(desktop.fixture.settingsFile, "utf8")).toContain('theme = "night-helm"');

    // Night Appearance has no reference image: captured as supplemental
    // coverage, explicitly not a match claim.
    const nightAppearanceState = (await page.evaluate(gatherScript(APPEARANCE_DEFS))) as GatheredState;
    const nightAppearanceRel = "foundation/night/appearance.png";
    await page.screenshot({ path: join(EVIDENCE_DIR, nightAppearanceRel), type: "png" });
    await recordRegions({
      themeKey: "night",
      manifestFile: null,
      capturePath: join(EVIDENCE_DIR, nightAppearanceRel),
      captureRel: nightAppearanceRel,
      rects: nightAppearanceState.regions,
      samples: nightAppearanceState.regionSamples,
      defs: APPEARANCE_DEFS,
      keyPrefix: "appearance:",
      supplementalReason:
        "no Night appearance reference exists; supplemental runtime coverage, not a visual match claim",
    });

    await closeSettings(page);
    await waitForIconsSettled(page);

    const state = (await page.evaluate(gatherScript(WORKSPACE_DEFS))) as GatheredState;
    expect(state.theme).toBe("night-helm");
    expect(state.density).toBe("default");
    expect(state.iconSize).toBe("medium");
    // The Daylight selection persists across the theme switch — the same
    // state the Night reference shows (cursor README.md, two selected rows).
    expect(state.panes.left.selected.sort()).toEqual(["architecture.pdf", "benchmarks.csv"]);
    expect(state.panes.left.cursor).toBe("README.md");
    const diffs = assertRowsAtPitch(state, manifest.mapping.densityCssPx.default);

    // Night token measurements against the manifest.
    expectTokenNear(
      state.tokens,
      "surface-base",
      manifestRegion(manifest, "night-workspace.png", "left-ordinary-row").surfaceSample.medianRgb,
      SURFACE_TOLERANCE,
      "the night reference listing",
    );
    expectTokenNear(
      state.tokens,
      "surface-raised",
      manifestRegion(manifest, "night-workspace.png", "shortcuts").surfaceSample.medianRgb,
      SURFACE_TOLERANCE,
      "the night reference shortcut bar",
    );
    expectTokenNear(
      state.tokens,
      "selection-bg",
      manifestRegion(manifest, "night-workspace.png", "left-selected-row").surfaceSample.medianRgb,
      SURFACE_TOLERANCE,
      "the night reference selected rows",
    );
    const night = cssDeclarations(tokensCss, ':root[data-theme="night-helm"]');
    // Night text-primary is pinned to its reference measurement by
    // refreshTokens.test.ts (240,243,246); the manifest's clipped night ink
    // probe reads a few channels lower, so here the live cascade is asserted
    // against the value tokens.css declares.
    expectDeclaredRole(state.tokens, night, "text-primary");
    expectCorrectedRole(state.tokens, night, "cursor-outline", 3, ["surface-base", "surface-raised"]);
    expectCorrectedRole(state.tokens, night, "danger", 4.5, ["surface-base", "surface-raised", "surface-sunken"]);
    expectCorrectedRole(state.tokens, night, "action", 4.5, ["surface-base", "surface-raised", "surface-sunken"]);

    const selectionBg = parseCssColor(state.tokens["selection-bg"]!);
    const cursorOutline = parseCssColor(state.tokens["cursor-outline"]!);
    expect(Math.max(...channelDelta(selectionBg, cursorOutline))).toBeGreaterThan(30);

    const captureRel = "foundation/night/workspace-selected.png";
    await page.screenshot({ path: join(EVIDENCE_DIR, captureRel), type: "png" });
    await recordRegions({
      themeKey: "night",
      manifestFile: "night-workspace.png",
      capturePath: join(EVIDENCE_DIR, captureRel),
      captureRel,
      rects: state.regions,
      samples: state.regionSamples,
      defs: WORKSPACE_DEFS,
    });
    for (const side of ["left", "right"] as const) {
      const rows = state.panes[side]!.rows;
      await recordRowsBlock({
        themeKey: "night",
        manifestFile: "night-workspace.png",
        side,
        capturePath: join(EVIDENCE_DIR, captureRel),
        rowsTop: rows[0]!.y,
        rowsLeft: state.regions[`${side}-ordinary-row`]![0],
        rowsWidth: state.regions[`${side}-ordinary-row`]![2],
        diffs: diffsFor(rows),
        expectedPitch: manifest.mapping.densityCssPx.default,
      });
    }

    // Night inactive-pane state.
    const rightRow = (name: string) =>
      page.getByTestId("pane-right-rows").locator(`.row[aria-label=${JSON.stringify(name)}]`).first();
    await rightRow(fixture.backupEntries[0]!.name).click();
    await expect(page.locator('.pane[data-side="right"][data-active="true"]')).toBeVisible({
      timeout: 10_000,
    });
    const inactive = (await page.evaluate(`(() => {
      const cursor = document.querySelector('.pane[data-side="left"] .row.row--cursor');
      const selected = document.querySelector('.pane[data-side="left"] .row.row--selected');
      return {
        cursorOutline: cursor ? getComputedStyle(cursor).outlineColor : null,
        selectionBg: selected ? getComputedStyle(selected).backgroundColor : null,
      };
    })()`)) as { cursorOutline: string | null; selectionBg: string | null };
    expect(
      Math.max(
        ...channelDelta(parseCssColor(inactive.cursorOutline!), parseCssColor(inactive.selectionBg!)),
      ),
    ).toBeGreaterThan(10);
    await waitForPaneEdgeSettled(page);
    const rightActiveRel = "foundation/night/workspace-right-active.png";
    await page.screenshot({ path: join(EVIDENCE_DIR, rightActiveRel), type: "png" });
    const theme = regionsFile.themes.night!;
    theme.states = {
      ...(theme.states ?? {}),
      "right-pane-active": {
        capture: rightActiveRel,
        activePane: "right",
        inactiveCursorOutline: inactive.cursorOutline,
        inactiveSelectionBg: inactive.selectionBg,
      },
    };

    await flushRegions();
  });

  test("captures compact and comfortable Daylight densities at their exact pitches", async ({
    tauriPage,
  }) => {
    test.setTimeout(240_000);
    if (!desktop || !fixture) throw new Error("desktop did not start");
    const page = await tauriPage.waitForWindow((w) => w.label === "main" || w.visible, {
      timeout: 30_000,
    });

    // Back to Daylight first: the density captures are Daylight evidence.
    await openSettings(page);
    await page.locator('[data-testid="appearance-theme-light"]').click();
    await expect(async () => {
      expect(await page.getAttribute("html", "data-theme")).toBe("light");
    }).toPass({ timeout: 15_000 });

    for (const density of ["compact", "comfortable"] as const) {
      const expected = manifest.mapping.densityCssPx[density]!;
      await page.locator(`[data-testid="appearance-density-${density}"]`).click();
      await expect(async () => {
        expect(await page.getAttribute("html", "data-density")).toBe(density);
      }).toPass({ timeout: 15_000 });
      expect(await readFile(desktop!.fixture.settingsFile, "utf8")).toContain(
        `density = "${density}"`,
      );
      await closeSettings(page);

      const state = (await page.evaluate(gatherScript(WORKSPACE_DEFS))) as GatheredState;
      const diffs = assertRowsAtPitch(state, expected);
      const captureRel = `foundation/daylight/workspace-${density}.png`;
      await page.screenshot({ path: join(EVIDENCE_DIR, captureRel), type: "png" });
      regionsFile.densities[density] = {
        expectedPitch: expected,
        livePitches: diffs,
        capture: captureRel,
        verdict: { kind: "match", reason: `${density} density rows at exactly ${expected}px` },
      };

      await openSettings(page);
    }

    // Restore the fixture's pinned default for a clean handoff.
    await page.locator('[data-testid="appearance-density-default"]').click();
    // Default density is the ABSENCE of the attribute (tokens.css: absent
    // means the default 33px grid) — the picker removes it.
    await expect(async () => {
      expect(await page.getAttribute("html", "data-density")).toBeNull();
    }).toPass({ timeout: 15_000 });
    await closeSettings(page);
    const restored = (await page.evaluate(gatherScript(WORKSPACE_DEFS))) as GatheredState;
    assertRowsAtPitch(restored, manifest.mapping.densityCssPx.default);

    await flushRegions();
  });

  test("checks document overflow at 1280x800 and, through the WM, at 1024x768", async ({
    tauriPage,
  }) => {
    test.setTimeout(180_000);
    if (!desktop || !fixture) throw new Error("desktop did not start");
    const page = await tauriPage.waitForWindow((w) => w.label === "main" || w.visible, {
      timeout: 30_000,
    });

    const overflow = async () =>
      (await page.evaluate(`(() => ({
        viewport: [innerWidth, innerHeight],
        clientWidth: document.documentElement.clientWidth,
        scrollWidth: document.documentElement.scrollWidth,
      }))()`)) as { viewport: [number, number]; clientWidth: number; scrollWidth: number };

    const before = await overflow();
    expect(before.viewport).toEqual([1280, 800]);
    expect(before.scrollWidth).toBeLessThanOrEqual(before.clientWidth);

    const resizeTo = async (width: number, height: number): Promise<boolean> => {
      let wid: string | null = null;
      try {
        // Match the window by PID (wmctrl -lp), not title: a previous worker's
        // window can still be closing and would win a title match.
        const { stdout } = await execFileAsync("wmctrl", ["-lp"]);
        for (const line of stdout.split("\n")) {
          const parts = line.trim().split(/\s+/);
          if (parts.length >= 5 && parts[2] === String(desktop!.process.pid)) {
            wid = parts[0]!;
            break;
          }
        }
        if (!wid) {
          console.error(`[resize] no window for pid ${desktop!.process.pid}; wmctrl -lp:\n${stdout}`);
          return false;
        }
        await execFileAsync("wmctrl", ["-i", "-r", wid, "-b", "remove,maximized_vert,maximized_horz"]);
        await execFileAsync("wmctrl", ["-i", "-r", wid, "-e", `0,60,60,${width},${height}`]);
      } catch {
        return false;
      }
      const deadline = Date.now() + 10_000;
      while (Date.now() < deadline) {
        const current = (await page.evaluate("[innerWidth, innerHeight]")) as [number, number];
        if (current[0] === width && current[1] === height) return true;
        await new Promise((resolve) => setTimeout(resolve, 250));
      }
      return false;
    };

    const resized = await resizeTo(1024, 768);
    if (!resized) {
      regionsFile.overflow["1024x768"] = {
        measured: null,
        verdict: {
          kind: "limit",
          reason:
            "the harness has no window-resize seam and the WM did not take the 1024x768 request; only the 1280x800 pinned size is verified",
        },
      };
    } else {
      const small = await overflow();
      expect(small.viewport).toEqual([1024, 768]);
      expect(
        small.scrollWidth,
        `document scrollWidth ${small.scrollWidth} exceeds clientWidth ${small.clientWidth} at 1024x768`,
      ).toBeLessThanOrEqual(small.clientWidth);
      const captureRel = "foundation/daylight/workspace-1024x768.png";
      await page.screenshot({ path: join(EVIDENCE_DIR, captureRel), type: "png" });
      regionsFile.overflow["1024x768"] = {
        measured: small,
        verdict: {
          kind: "match",
          reason: "no document-level horizontal overflow at 1024x768 (window resized through the WM)",
        },
      };
      const restored = await resizeTo(1280, 800);
      expect(restored, "the window did not restore to 1280x800").toBe(true);
    }

    await flushRegions();
  });

  test("the evidence on disk is complete and no region verdict is a failure", async () => {
    const workspaceIds = manifestRegions(manifest, "daylight-workspace.png").map((r) => r.id);
    const appearanceIds = manifestRegions(manifest, "appearance-settings.png").map((r) => r.id);

    const regionsRaw = await readFile(join(FOUNDATION_DIR, "regions.json"), "utf8");
    const regions = JSON.parse(regionsRaw) as {
      themes: Record<string, { regions: Record<string, RegionReading> }>;
      densities: Record<string, { expectedPitch: number; verdict: { kind: string } }>;
      overflow: Record<string, { verdict: { kind: string } }>;
    };

    for (const theme of ["daylight", "night"]) {
      const themeEntry = regions.themes[theme];
      expect(themeEntry, `regions.json has no ${theme} theme`).toBeDefined();
      for (const id of [...workspaceIds, "left-rows-block", "right-rows-block"]) {
        const entry = themeEntry.regions[id];
        expect(entry, `${theme}/${id} has no reading`).toBeDefined();
        expect(
          entry.verdict.kind,
          `${theme}/${id} verdict failed: ${JSON.stringify(entry.verdict)}`,
        ).not.toBe("fail");
        expect(entry.captures.reference, `${theme}/${id} has no reference crop`).not.toBeNull();
        if (entry.liveRect !== null) {
          expect(entry.captures.render, `${theme}/${id} has no render crop`).not.toBeNull();
          expect(entry.captures.sideBySide, `${theme}/${id} has no side-by-side`).not.toBeNull();
        }
      }
    }

    const daylight = regions.themes.daylight!;
    for (const id of appearanceIds) {
      const entry = daylight.regions[`appearance:${id}`];
      expect(entry, `daylight/appearance:${id} has no reading`).toBeDefined();
      expect(entry.verdict.kind, `appearance:${id} verdict failed`).not.toBe("fail");
    }
    const nightDialog = regions.themes.night!.regions["appearance:dialog"];
    expect(nightDialog, "night appearance dialog was not captured").toBeDefined();
    expect(nightDialog.verdict.kind).toBe("supplemental");

    for (const [density, expected] of Object.entries(manifest.mapping.densityCssPx)) {
      const entry = regions.densities[density];
      expect(entry, `no ${density} density reading`).toBeDefined();
      expect(entry.expectedPitch).toBe(expected);
      expect(entry.verdict.kind, `density ${density} failed`).toBe("match");
    }

    expect(regions.overflow["1280x800"]?.verdict.kind).toBe("match");
    expect(["match", "limit"], "1024x768 must be verified or recorded as a limit").toContain(
      regions.overflow["1024x768"]?.verdict.kind,
    );

    const environment = JSON.parse(
      await readFile(join(FOUNDATION_DIR, "environment.json"), "utf8"),
    ) as {
      commit: string | null;
      binarySha256: string;
      frontend: { assets: { file: string; embeddedInBinary: boolean }[] };
    };
    expect(environment.commit).not.toBeNull();
    expect(environment.binarySha256).toMatch(/^[0-9a-f]{64}$/);
    for (const asset of environment.frontend.assets) {
      expect(asset.embeddedInBinary, `${asset.file} is not embedded in the captured binary`).toBe(true);
    }
  });
});

/** Consecutive row-top deltas for one pane's visible rows. */
function diffsFor(rows: { y: number }[]): number[] {
  const diffs: number[] = [];
  for (let i = 1; i < rows.length; i += 1) {
    diffs.push(rows[i]!.y - rows[i - 1]!.y);
  }
  return diffs;
}
