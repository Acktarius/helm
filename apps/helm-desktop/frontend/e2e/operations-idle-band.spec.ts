/**
 * The idle activity strip's recorded height — measured in the real webview.
 *
 * `design/workspace-refresh/VISUAL-CONTRACT.md` ("Idle activity strip 33px →
 * 25px") records a user decision taken on 2026-09-08 after the trade was
 * measured: while the queue is idle the strip is 25px, which is a 24px control
 * plus `.activity-row`'s 1px `border-top`, and Undo is 36×24 there — exactly
 * WCAG 2.2 SC 2.5.8's minimum target size and deliberately not below it.
 * OPERATIONS.md's "28–32px idle band" is a suggested design target; the
 * recorded decision outranks it.
 *
 * That decision has now been undone twice by rules written for the WORKING
 * band: the first attempt left Undo out of the halved padding and the strip
 * stayed at 33px, and task 8.4's `min-height: var(--control-height)` — correct
 * for single/two/many, where Undo shares the action buttons' line — silently
 * made the idle padding rule inert again. Neither was visible to a source
 * assertion, because both rules were present and both read correctly; only
 * the laid-out box shows which one won. Hence this spec.
 *
 * It guards BOTH halves of the decision in one run: the idle strip at its
 * recorded height, and Undo back at control height the moment a job starts.
 *
 * Runtime caller: Playwright → packaged helm-desktop → queue store → engine.
 */
import { resolve } from "node:path";

import type { Page } from "@playwright/test";

import { expect, test } from "./fixtures.ts";
import { startDesktopWithFixture, stopDesktop, type RunningDesktop } from "./helpers/app.ts";
import {
  ATTACH_TIMEOUT_MS,
  BULK_DIR_NAME,
  CHILD_ENV,
  COPY_TIMEOUT_MS,
  createOperationsFixture,
  openSourceAndDest,
  selectNames,
  startCopy,
  waitForActivity,
  waitForIdleBand,
  waitForMainWindow,
  type OperationsFixture,
} from "./helpers/operations.ts";
import { verifyBinaryFrontendAssets } from "./helpers/visualCapture.ts";

/**
 * The recorded decision, cited rather than derived: these two numbers are the
 * contract this spec exists to hold, and the relation below proves the strip's
 * height really is that control plus that border, not a coincidence.
 */
const RECORDED_IDLE_BAND_PX = 25;
const RECORDED_IDLE_UNDO_HEIGHT_PX = 24;
const RECORDED_IDLE_UNDO_MIN_WIDTH_PX = 36;

interface Measured {
  error?: string;
  mode: string | null;
  bandHeight: number;
  borderTop: number;
  controlHeightToken: string;
  undo: { w: number; h: number } | null;
  queueToggle: { w: number; h: number; text: string } | null;
  tallestOnLine: { name: string; h: number } | null;
}

const PROBE = `(() => {
  const band = document.querySelector('[data-testid="global-activity-row"]');
  if (!band) return { error: "no activity band on screen" };
  const size = (el) => {
    if (!el) return null;
    const r = el.getBoundingClientRect();
    return { w: r.width, h: r.height };
  };
  const undo = band.querySelector(".activity-row__undo-button");
  const toggle = band.querySelector(".activity-row__queue-toggle");
  let tallestOnLine = null;
  for (const el of band.querySelectorAll("button, span, svg, div")) {
    const cs = getComputedStyle(el);
    // Only things that actually take part in the strip's height: an
    // out-of-flow or hidden box (the Undo tooltip) cannot set it.
    if (cs.position === "absolute" || cs.position === "fixed") continue;
    if (cs.visibility === "hidden" || cs.display === "none") continue;
    const r = el.getBoundingClientRect();
    if (r.height <= 0) continue;
    if (!tallestOnLine || r.height > tallestOnLine.h) {
      tallestOnLine = { name: el.className && el.className.baseVal !== undefined ? el.className.baseVal : String(el.className || el.tagName), h: r.height };
    }
  }
  return {
    mode: band.getAttribute("data-activity"),
    bandHeight: band.getBoundingClientRect().height,
    borderTop: parseFloat(getComputedStyle(band).borderTopWidth),
    controlHeightToken: getComputedStyle(document.documentElement).getPropertyValue("--control-height").trim(),
    undo: size(undo),
    queueToggle: toggle ? { ...size(toggle), text: (toggle.textContent ?? "").trim() } : null,
    tallestOnLine,
  };
})()`;

async function measure(page: Page): Promise<Measured> {
  const measured = (await page.evaluate(PROBE)) as Measured;
  expect(measured.error, `${measured.error}`).toBeUndefined();
  return measured;
}

let desktop: RunningDesktop | undefined;
let fixture: OperationsFixture | undefined;

test.beforeAll(async () => {
  test.setTimeout(180_000);
  const selectedBinary = process.env.HELM_DESKTOP_BIN;
  if (!selectedBinary) throw new Error("HELM_DESKTOP_BIN must select the exact release binary");
  fixture = await createOperationsFixture({ withBulk: true });
  desktop = await startDesktopWithFixture(fixture, ATTACH_TIMEOUT_MS, CHILD_ENV);
  expect(resolve(desktop.binary)).toBe(resolve(selectedBinary));
  const assets = await verifyBinaryFrontendAssets(desktop.binary);
  expect(
    assets.assets.every((asset) => asset.embeddedInBinary),
    "helm-desktop must embed the current frontend dist — rebuild the frontend AND the binary",
  ).toBe(true);
});

test.afterAll(async () => {
  if (desktop) await stopDesktop(desktop.process);
});

test.describe("idle activity strip — the recorded 25px band", () => {
  test.describe.configure({ mode: "serial" });
  test.use({ mode: "tauri" });

  test("idle keeps its 25px strip with a 36×24 Undo, and the working band gets control height back", async ({
    tauriPage,
  }) => {
    test.setTimeout(300_000);
    if (!desktop || !fixture) throw new Error("operations fixture did not start");
    const page = await waitForMainWindow(tauriPage);
    // Panes first: navigating them starts no job, so the strip is still idle
    // when it is measured, and the copy below has somewhere to come from.
    await openSourceAndDest(page, fixture);
    await waitForIdleBand(page);

    const idle = await measure(page);
    expect(idle.mode, "the band must be idle to measure the idle strip").toBe("idle");
    expect(idle.undo, "the idle strip keeps its global Undo").not.toBeNull();
    expect(idle.queueToggle, "the idle strip keeps its History disclosure").not.toBeNull();

    expect(
      idle.undo!.h,
      `Undo is ${idle.undo!.h}px tall in the idle strip; the recorded decision is ${RECORDED_IDLE_UNDO_HEIGHT_PX}px — WCAG 2.2 SC 2.5.8's minimum target, and not below it`,
    ).toBe(RECORDED_IDLE_UNDO_HEIGHT_PX);
    expect(
      idle.undo!.w,
      `Undo is ${idle.undo!.w}px wide in the idle strip; the recorded minimum is ${RECORDED_IDLE_UNDO_MIN_WIDTH_PX}px`,
    ).toBeGreaterThanOrEqual(RECORDED_IDLE_UNDO_MIN_WIDTH_PX);

    // Nothing else on the idle line may be taller than that control — the
    // strip's height is whatever the tallest thing on it is, which is how
    // the 25px decision was lost twice.
    expect(
      idle.tallestOnLine!.h,
      `${idle.tallestOnLine!.name} is ${idle.tallestOnLine!.h}px tall and sets the idle strip's height`,
    ).toBeLessThanOrEqual(RECORDED_IDLE_UNDO_HEIGHT_PX);

    // The relation, so the number above is not a coincidence: the strip is
    // that control plus `.activity-row`'s own border.
    expect(
      idle.bandHeight,
      `the idle strip measured ${idle.bandHeight}px — ${JSON.stringify(idle)}`,
    ).toBe(idle.tallestOnLine!.h + idle.borderTop);
    expect(
      idle.bandHeight,
      `the idle strip measured ${idle.bandHeight}px; the recorded decision is ${RECORDED_IDLE_BAND_PX}px`,
    ).toBe(RECORDED_IDLE_BAND_PX);

    // The other half of the decision: the working band keeps Undo on the
    // action buttons' line at control height (task 8.4). Idle is the
    // exception, not a new global size.
    await selectNames(page, [BULK_DIR_NAME]);
    await startCopy(page);
    await waitForActivity(page, "single");
    await expect(page.locator('.activity-row__control[data-action="pause"]')).toBeVisible({
      timeout: COPY_TIMEOUT_MS,
    });
    const working = await measure(page);
    const controlHeight = parseFloat(working.controlHeightToken);
    expect(controlHeight, "--control-height must resolve to a length").toBeGreaterThan(0);
    expect(
      working.undo!.h,
      `the working band's Undo is ${working.undo!.h}px, not the shared control height ${controlHeight}px`,
    ).toBe(controlHeight);
    expect(
      working.undo!.h,
      "the working band's Undo must be taller than the idle strip's",
    ).toBeGreaterThan(idle.undo!.h);
  });
});
