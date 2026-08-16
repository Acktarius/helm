import { resolve } from "node:path";

import { startDesktopWithFixture, stopDesktop, type RunningDesktop } from "./helpers/app.ts";
import { createLivePaneChromeFixture, type LivePaneChromeFixture } from "./helpers/fixture.ts";
import { expect, test } from "./fixtures.ts";

const ASSERT_TIMEOUT_MS = 20_000;

let desktop: RunningDesktop | undefined;
let fixture: LivePaneChromeFixture | undefined;

test.beforeAll(async () => {
  const selectedBinary = process.env.HELM_DESKTOP_BIN;
  if (!selectedBinary) throw new Error("HELM_DESKTOP_BIN must select the exact release binary");
  fixture = await createLivePaneChromeFixture();
  desktop = await startDesktopWithFixture(fixture);
  expect(resolve(desktop.binary)).toBe(resolve(selectedBinary));
});

test.afterAll(async () => {
  if (desktop) await stopDesktop(desktop.process);
  desktop = undefined;
});

test.describe("pane capacity in the real WebKit product", () => {
  test.use({ mode: "tauri" });

  test("hydrates both cold panes automatically while listing stays usable and aligned", async ({ tauriPage }) => {
    test.setTimeout(120_000);
    if (!desktop || !fixture) throw new Error("helm-desktop fixture did not start");

    const page = await tauriPage.waitForWindow((window) => window.label === "main" || window.visible, {
      timeout: 30_000,
    });
    await page.waitForSelector('[data-testid="pane-left"]', 30_000);

    const initialLayout: Array<{
      stripTop: number;
      stripHeight: number;
      filterTop: number;
      direct: boolean;
      beforeRows: boolean;
    }> = [];
    const initialStates: string[] = [];
    for (const side of ["left", "right"] as const) {
      const pane = page.getByTestId(`pane-${side}`);
      const strip = pane.getByTestId(`pane-${side}-capacity`);
      await expect(strip).toBeVisible({ timeout: ASSERT_TIMEOUT_MS });

      const initial = await strip.evaluate((element) => {
        const filter = element.nextElementSibling;
        const rows = element.parentElement?.querySelector('[data-testid$="-rows"]');
        if (!(filter instanceof HTMLElement) || !(rows instanceof HTMLElement) || !element.parentElement) {
          throw new Error("capacity strip is not a direct panel child before filter and rows");
        }
        const stripRect = element.getBoundingClientRect();
        return {
          state: element.getAttribute("data-capacity-state"),
          copy: element.textContent?.trim() ?? "",
          meters: element.querySelectorAll('[role="meter"]').length,
          tracks: element.querySelectorAll('[data-testid$="-capacity-track"]').length,
          fills: element.querySelectorAll('[data-testid$="-capacity-fill"]').length,
          stripTop: stripRect.top,
          stripHeight: stripRect.height,
          filterTop: filter.getBoundingClientRect().top,
          direct: filter.classList.contains("panel__filter") && rows.parentElement === element.parentElement,
          beforeRows: Boolean(element.compareDocumentPosition(rows) & Node.DOCUMENT_POSITION_FOLLOWING),
        };
      });
      expect(initial.state).toMatch(/^(pending|known)$/);
      initialStates.push(`${side}:${initial.state}`);
      if (initial.state === "pending") {
        expect(initial.copy).toBe("Checking space…");
        expect(initial.meters).toBe(0);
        expect(initial.tracks).toBe(0);
        expect(initial.fills).toBe(0);
      } else {
        expect(initial.copy).toMatch(/used\s+·\s+.*free/);
        expect(initial.meters).toBe(1);
        expect(initial.tracks).toBe(1);
        expect(initial.fills).toBe(1);
      }
      expect(initial.direct).toBe(true);
      expect(initial.beforeRows).toBe(true);
      initialLayout.push({
        stripTop: initial.stripTop,
        stripHeight: initial.stripHeight,
        filterTop: initial.filterTop,
        direct: initial.direct,
        beforeRows: initial.beforeRows,
      });
    }
    console.info(`Initial pane capacity states: ${initialStates.join(", ")}`);
    expect(initialLayout[0]).toEqual(initialLayout[1]);

    for (const side of ["left", "right"] as const) {
      const pane = page.getByTestId(`pane-${side}`);
      const rows = pane.getByTestId(`pane-${side}-rows`).locator(".row");
      await expect(rows).not.toHaveCount(0, { timeout: ASSERT_TIMEOUT_MS });
      await expect(rows.filter({ hasText: fixture.entryNames[0]! })).toBeVisible();
      await expect(pane.getByTestId(`pane-${side}-quick-filter`)).toBeEnabled();
    }

    const knownLayout: Array<{ stripTop: number; stripHeight: number; filterTop: number }> = [];
    for (const side of ["left", "right"] as const) {
      const paneLabel = side === "left" ? "Left pane" : "Right pane";
      const pane = page.getByTestId(`pane-${side}`);
      const strip = pane.getByTestId(`pane-${side}-capacity`);
      const meter = strip.getByRole("meter", { name: `${paneLabel} used space` });
      const track = pane.getByTestId(`pane-${side}-capacity-track`);
      const fill = pane.getByTestId(`pane-${side}-capacity-fill`);

      await expect(strip).toHaveAttribute("data-capacity-state", "known", { timeout: ASSERT_TIMEOUT_MS });
      await expect(strip).toContainText(/used\s+·\s+.*free/);
      await expect(meter).toHaveAttribute("aria-valuemin", "0");
      await expect(meter).toHaveAttribute("aria-valuemax", /^\d+$/);
      await expect(meter).toHaveAttribute("aria-valuenow", /^\d+$/);
      await expect(meter).toHaveAttribute("aria-valuetext", /.+ used, .+ free, .+ total/);
      await expect(strip.locator("[aria-live]")).toHaveCount(0);

      const now = Number(await meter.getAttribute("aria-valuenow"));
      const max = Number(await meter.getAttribute("aria-valuemax"));
      expect(now).toBeGreaterThan(0);
      expect(now).toBeLessThanOrEqual(max);
      const trackBox = await track.boundingBox();
      const fillBox = await fill.boundingBox();
      expect(trackBox, `${paneLabel} capacity track has no layout box`).not.toBeNull();
      expect(fillBox, `${paneLabel} capacity fill has no layout box`).not.toBeNull();
      expect(fillBox!.width).toBeGreaterThan(0);
      expect(fillBox!.width).toBeLessThanOrEqual(trackBox!.width);

      const motion = await fill.evaluate((element) => {
        const style = getComputedStyle(element);
        return { transition: style.transitionDuration, animation: style.animationName };
      });
      expect(motion).toEqual({ transition: "0s", animation: "none" });
      const stripBox = await strip.boundingBox();
      const filterTop = Number(await pane.getByTestId(`pane-${side}-quick-filter`).evaluate((element) => {
        const filter = element.parentElement;
        if (!(filter instanceof HTMLElement)) throw new Error("quick-filter row missing");
        return filter.getBoundingClientRect().top;
      }));
      expect(stripBox).not.toBeNull();
      knownLayout.push({ stripTop: stripBox!.y, stripHeight: stripBox!.height, filterTop });
    }
    expect(knownLayout[0]).toEqual(knownLayout[1]);
    expect(knownLayout[0]!.stripHeight).toBe(initialLayout[0]!.stripHeight);

    const fillColors = async () => page.evaluate(`(() => {
      const active = document.querySelector('.pane[data-active="true"] .panel__capacity-fill');
      const inactive = document.querySelector('.pane[data-active="false"] .panel__capacity-fill');
      if (!(active instanceof HTMLElement) || !(inactive instanceof HTMLElement)) throw new Error('capacity fills missing');
      const tokenColor = (name) => {
        const probe = document.createElement('span');
        probe.style.backgroundColor = 'var(' + name + ')';
        document.body.append(probe);
        const color = getComputedStyle(probe).backgroundColor;
        probe.remove();
        return color;
      };
      return {
        active: getComputedStyle(active).backgroundColor,
        inactive: getComputedStyle(inactive).backgroundColor,
        accent: tokenColor('--accent'),
        neutral: tokenColor('--border-strong'),
      };
    })()`);
    const before = await fillColors();
    expect(before.active).toBe(before.accent);
    expect(before.inactive).toBe(before.neutral);

    const inactiveSide = await page.getAttribute('.pane[data-active="false"]', "data-side");
    expect(inactiveSide).toMatch(/^(left|right)$/);
    await page.getByTestId(`pane-${inactiveSide}-rows`).locator('[role="option"]').first().click();
    await expect(page.locator(`.pane[data-side="${inactiveSide}"]`)).toHaveAttribute("data-active", "true");
    const after = await fillColors();
    expect(after.active).toBe(after.accent);
    expect(after.inactive).toBe(after.neutral);

    const separator = page.getByTestId("pane-separator");
    await page.evaluate(`(() => {
      const separator = document.querySelector('[data-testid="pane-separator"]');
      if (!(separator instanceof HTMLElement) || !separator.parentElement) throw new Error('pane separator missing');
      const pointerId = 93;
      const captured = new Set();
      Object.defineProperties(separator, {
        setPointerCapture: { configurable: true, value: (id) => captured.add(id) },
        hasPointerCapture: { configurable: true, value: (id) => captured.has(id) },
        releasePointerCapture: { configurable: true, value: (id) => captured.delete(id) },
      });
      try {
        const parent = separator.parentElement.getBoundingClientRect();
        const startX = separator.getBoundingClientRect().left + separator.getBoundingClientRect().width / 2;
        const targetX = parent.left + parent.width * 0.75;
        const dispatch = (type, clientX) => separator.dispatchEvent(new PointerEvent(type, {
          bubbles: true, cancelable: true, button: 0,
          buttons: type === 'pointerup' ? 0 : 1,
          clientX, pointerId, pointerType: 'mouse',
        }));
        dispatch('pointerdown', startX);
        dispatch('pointermove', targetX);
        dispatch('pointerup', targetX);
      } finally {
        delete separator.setPointerCapture;
        delete separator.hasPointerCapture;
        delete separator.releasePointerCapture;
      }
    })()`);
    await expect(separator).toHaveAttribute("aria-valuenow", "75", { timeout: ASSERT_TIMEOUT_MS });

    const narrowPane = page.getByTestId("pane-right");
    const narrowStrip = narrowPane.getByTestId("pane-right-capacity");
    const narrowWidth = Number(await narrowPane.evaluate((element) => element.getBoundingClientRect().width));
    expect(narrowWidth).toBeLessThanOrEqual(30 * 16);
    await expect(narrowStrip.getByRole("meter", { name: "Right pane used space" })).toBeVisible();
    await expect(narrowStrip.locator(".panel__capacity-used")).toBeHidden();
    await expect(narrowStrip.locator(".panel__capacity-free")).toBeVisible();

    const narrowLayout = await page.evaluate(`(() => {
      const measure = (side) => {
        const pane = document.querySelector('[data-testid="pane-' + side + '"]');
        const strip = pane?.querySelector('[data-testid="pane-' + side + '-capacity"]');
        const filter = pane?.querySelector('[data-testid="pane-' + side + '-quick-filter"]')?.parentElement;
        const crumbs = pane?.querySelector('.panel__breadcrumbs');
        if (!(pane instanceof HTMLElement) || !(strip instanceof HTMLElement)
            || !(filter instanceof HTMLElement) || !(crumbs instanceof HTMLElement)) {
          throw new Error(side + ' pane alignment surfaces missing');
        }
        return {
          stripHeight: strip.getBoundingClientRect().height,
          filterTop: filter.getBoundingClientRect().top,
          breadcrumbOverflowX: getComputedStyle(crumbs).overflowX,
          breadcrumbClientWidth: crumbs.clientWidth,
          breadcrumbScrollWidth: crumbs.scrollWidth,
          breadcrumbButtonHeights: Array.from(crumbs.querySelectorAll('button'))
            .map((button) => button.getBoundingClientRect().height),
        };
      };
      return { left: measure('left'), right: measure('right') };
    })()`);
    expect(narrowLayout.left.stripHeight).toBe(knownLayout[0]!.stripHeight);
    expect(narrowLayout.right.stripHeight).toBe(knownLayout[1]!.stripHeight);
    expect(narrowLayout.left.filterTop).toBe(narrowLayout.right.filterTop);
    expect(narrowLayout.right.breadcrumbOverflowX).toBe("auto");
    expect(narrowLayout.right.breadcrumbScrollWidth).toBeGreaterThan(narrowLayout.right.breadcrumbClientWidth);
    expect(new Set(narrowLayout.right.breadcrumbButtonHeights).size).toBe(1);
  });
});
