import { rm, writeFile } from "node:fs/promises";
import { join, resolve } from "node:path";

import { startDesktopWithFixture, stopDesktop, type RunningDesktop } from "./helpers/app.ts";
import { createSmokeFixture, type SmokeFixture } from "./helpers/fixture.ts";
import { expect, test } from "./fixtures.ts";

const ASSERT_TIMEOUT_MS = 20_000;
const CONTEXT_ROWS = 4;

let desktop: RunningDesktop | undefined;
let fixture: SmokeFixture | undefined;

test.beforeAll(async () => {
  const selectedBinary = process.env.HELM_DESKTOP_BIN;
  if (!selectedBinary) throw new Error("HELM_DESKTOP_BIN must select the exact release binary");

  fixture = await createSmokeFixture();
  const addedNames = Array.from({ length: 240 }, (_, index) =>
    `scroll-margin-${String(index).padStart(3, "0")}.txt`
  );
  for (const name of addedNames) {
    await writeFile(join(fixture.root, name), `${name}\n`, "utf8");
  }
  fixture.entryNames.push(...addedNames);

  desktop = await startDesktopWithFixture(fixture);
  expect(resolve(desktop.binary)).toBe(resolve(selectedBinary));
});

test.afterAll(async () => {
  if (desktop) await stopDesktop(desktop.process);
  if (fixture) await rm(fixture.isolation, { recursive: true, force: true });
  desktop = undefined;
  fixture = undefined;
});

test.describe("cursor scroll margin in the real WebKit product", () => {
  test.use({ mode: "tauri" });

  test("Arrow navigation keeps four full context rows below and above the core cursor", async ({
    tauriPage,
  }) => {
    test.setTimeout(120_000);
    if (!desktop || !fixture) throw new Error("helm-desktop fixture did not start");

    const page = await tauriPage.waitForWindow((window) => window.label === "main" || window.visible, {
      timeout: 30_000,
    });
    await page.waitForSelector('[data-testid="pane-left"]', 30_000);

    const activeSide = await page.getAttribute('.pane[data-active="true"]', "data-side");
    expect(activeSide, "exactly one pane must own keyboard navigation").toMatch(/^(left|right)$/);
    const scroller = page.getByTestId(`pane-${activeSide}-rows`);
    const cursor = scroller.locator(".row--cursor");
    const firstRow = scroller.locator(".row").first();
    await expect(firstRow, "the large fixture must render its first row").toBeVisible({
      timeout: ASSERT_TIMEOUT_MS,
    });
    await firstRow.click();
    await expect(cursor, "the active pane must project the core cursor").toHaveCount(1, {
      timeout: ASSERT_TIMEOUT_MS,
    });

    type Geometry = {
      cursorIndex: number;
      rowHeight: number;
      viewportHeight: number;
      scrollTop: number;
      total: number;
    };
    const geometry = async (): Promise<Geometry> => {
      const measured = await scroller.evaluate((element) => {
        const cursorRow = element.querySelector(".row--cursor");
        if (!(element instanceof HTMLElement) || !(cursorRow instanceof HTMLElement)) {
          throw new Error("active pane scroller or cursor row is missing");
        }
        return {
          cursorPosition: Number(cursorRow.getAttribute("aria-posinset")),
          rowHeight: cursorRow.getBoundingClientRect().height,
          viewportHeight: element.clientHeight,
          scrollTop: element.scrollTop,
          total: Number(cursorRow.getAttribute("aria-setsize")),
        };
      });
      expect(measured.cursorPosition).toBeGreaterThan(0);
      expect(measured.rowHeight).toBeGreaterThan(0);
      expect(measured.viewportHeight).toBeGreaterThan(measured.rowHeight * (CONTEXT_ROWS * 2 + 1));
      expect(measured.total).toBeGreaterThan(
        Math.ceil(measured.viewportHeight / measured.rowHeight) + CONTEXT_ROWS,
      );
      return {
        cursorIndex: measured.cursorPosition - 1,
        rowHeight: measured.rowHeight,
        viewportHeight: measured.viewportHeight,
        scrollTop: measured.scrollTop,
        total: measured.total,
      };
    };
    const settlePaint = async () => {
      await scroller.evaluate(
        () => new Promise<void>((done) => requestAnimationFrame(() => requestAnimationFrame(done))),
      );
    };
    const visualGeometry = async () =>
      scroller.evaluate((element) => {
        const cursorRow = element.querySelector(".row--cursor");
        if (!(element instanceof HTMLElement) || !(cursorRow instanceof HTMLElement)) {
          throw new Error("visual cursor geometry is missing");
        }
        const scrollerRect = element.getBoundingClientRect();
        const cursorRect = cursorRow.getBoundingClientRect();
        const viewportTop = scrollerRect.top + element.clientTop;
        const viewportBottom = viewportTop + element.clientHeight;
        return {
          rowHeight: cursorRect.height,
          gapAbove: cursorRect.top - viewportTop,
          gapBelow: viewportBottom - cursorRect.bottom,
        };
      });
    const pressAndWait = async (key: "ArrowDown" | "ArrowUp", expectedIndex: number) => {
      await page.keyboard.press(key);
      await expect(
        cursor,
        `${key} must land the core cursor at zero-based index ${expectedIndex}`,
      ).toHaveAttribute("aria-posinset", String(expectedIndex + 1), {
        timeout: ASSERT_TIMEOUT_MS,
      });
      await settlePaint();
    };

    const initial = await geometry();
    const tolerance = initial.rowHeight / 100;
    expect(initial.scrollTop).toBeLessThanOrEqual(tolerance);

    const marginPx = CONTEXT_ROWS * initial.rowHeight;
    const firstDownScrollIndex = Math.floor(
      (initial.scrollTop + initial.viewportHeight - marginPx) / initial.rowHeight,
    );
    expect(firstDownScrollIndex).toBeGreaterThan(initial.cursorIndex);
    expect(firstDownScrollIndex).toBeLessThan(initial.total - CONTEXT_ROWS);

    for (let index = initial.cursorIndex + 1; index < firstDownScrollIndex; index += 1) {
      await pressAndWait("ArrowDown", index);
    }
    const downSafe = await geometry();
    expect(
      Math.abs(downSafe.scrollTop - initial.scrollTop),
      "scrollTop changed while the cursor still had four full rows below",
    ).toBeLessThanOrEqual(tolerance);

    await pressAndWait("ArrowDown", firstDownScrollIndex);
    const downTriggered = await geometry();
    const expectedDownScroll =
      (firstDownScrollIndex + 1) * downTriggered.rowHeight +
      CONTEXT_ROWS * downTriggered.rowHeight -
      downTriggered.viewportHeight;
    expect(
      downTriggered.scrollTop,
      "downward navigation must scroll before the cursor reaches the viewport edge",
    ).toBeGreaterThan(initial.scrollTop + tolerance);
    expect(Math.abs(downTriggered.scrollTop - expectedDownScroll)).toBeLessThanOrEqual(tolerance);
    expect(
      downTriggered.viewportHeight -
        ((downTriggered.cursorIndex + 1) * downTriggered.rowHeight - downTriggered.scrollTop),
      "the first downward scroll must leave four full rows below the cursor",
    ).toBeGreaterThanOrEqual(CONTEXT_ROWS * downTriggered.rowHeight - tolerance);

    const extraDownMoves = Math.max(
      CONTEXT_ROWS + 1,
      Math.floor(downTriggered.viewportHeight / downTriggered.rowHeight / 2),
    );
    for (let step = 1; step <= extraDownMoves; step += 1) {
      await pressAndWait("ArrowDown", firstDownScrollIndex + step);
    }

    const upwardStart = await geometry();
    const sustainedDownVisual = await visualGeometry();
    expect(
      sustainedDownVisual.gapBelow,
      "sustained ArrowDown must keep the cursor near the bottom with four rows below",
    ).toBeGreaterThanOrEqual(CONTEXT_ROWS * sustainedDownVisual.rowHeight - tolerance);
    expect(
      Math.abs(sustainedDownVisual.gapBelow - CONTEXT_ROWS * sustainedDownVisual.rowHeight),
      "sustained ArrowDown cursor must sit tightly on the bottom four-row boundary",
    ).toBeLessThanOrEqual(tolerance);
    const firstUpScrollIndex = Math.ceil(
      (upwardStart.scrollTop + CONTEXT_ROWS * upwardStart.rowHeight) / upwardStart.rowHeight,
    ) - 1;
    expect(firstUpScrollIndex).toBeGreaterThan(CONTEXT_ROWS - 1);
    expect(firstUpScrollIndex).toBeLessThan(upwardStart.cursorIndex);

    for (let index = upwardStart.cursorIndex - 1; index > firstUpScrollIndex; index -= 1) {
      await pressAndWait("ArrowUp", index);
    }
    const upSafe = await geometry();
    expect(
      Math.abs(upSafe.scrollTop - upwardStart.scrollTop),
      "scrollTop changed while the cursor still had four full rows above",
    ).toBeLessThanOrEqual(tolerance);

    await pressAndWait("ArrowUp", firstUpScrollIndex);
    const upTriggered = await geometry();
    const sustainedUpVisual = await visualGeometry();
    const expectedUpScroll =
      firstUpScrollIndex * upTriggered.rowHeight - CONTEXT_ROWS * upTriggered.rowHeight;
    expect(
      upTriggered.scrollTop,
      "upward navigation must scroll before the cursor reaches the viewport edge",
    ).toBeLessThan(upwardStart.scrollTop - tolerance);
    expect(Math.abs(upTriggered.scrollTop - expectedUpScroll)).toBeLessThanOrEqual(tolerance);
    expect(
      upTriggered.cursorIndex * upTriggered.rowHeight - upTriggered.scrollTop,
      "the first upward scroll must leave four full rows above the cursor",
    ).toBeGreaterThanOrEqual(CONTEXT_ROWS * upTriggered.rowHeight - tolerance);
    expect(
      sustainedUpVisual.gapAbove,
      "sustained ArrowUp must keep the cursor near the top with four rows above",
    ).toBeGreaterThanOrEqual(CONTEXT_ROWS * sustainedUpVisual.rowHeight - tolerance);
    expect(
      Math.abs(sustainedUpVisual.gapAbove - CONTEXT_ROWS * sustainedUpVisual.rowHeight),
      "sustained ArrowUp cursor must sit tightly on the top four-row boundary",
    ).toBeLessThanOrEqual(tolerance);

    const rows = scroller.locator(".row");
    const heldStartPosition = Number(await rows.first().getAttribute("aria-posinset"));
    const heldRowCount = await rows.count();
    const visibleWindowRows = Math.ceil(upTriggered.viewportHeight / upTriggered.rowHeight) + 1;
    const manualFirstVisibleIndex = heldStartPosition - 1 + heldRowCount - visibleWindowRows + 1;
    const manualCursorIndex = manualFirstVisibleIndex - (CONTEXT_ROWS * 2 + 1);
    expect(manualCursorIndex).toBeGreaterThan(upTriggered.cursorIndex);
    expect(manualFirstVisibleIndex + visibleWindowRows).toBeLessThan(upTriggered.total);

    for (let index = upTriggered.cursorIndex + 1; index <= manualCursorIndex; index += 1) {
      await pressAndWait("ArrowDown", index);
    }
    const beforeManualScroll = await geometry();
    expect(beforeManualScroll.cursorIndex).toBe(manualCursorIndex);

    const manualTarget = await scroller.evaluate((element) => {
      const renderedRows = Array.from(element.querySelectorAll(".row"));
      const firstRow = renderedRows[0];
      if (!(element instanceof HTMLElement) || !(firstRow instanceof HTMLElement)) {
        throw new Error("manual-scroll target geometry is missing");
      }
      const rowHeight = firstRow.getBoundingClientRect().height;
      const heldStart = Number(firstRow.getAttribute("aria-posinset")) - 1;
      const visibleRows = Math.ceil(element.clientHeight / rowHeight) + 1;
      const firstVisible = heldStart + renderedRows.length - visibleRows + 1;
      return {
        firstVisible,
        heldStart,
        heldRows: renderedRows.length,
        scrollTop: firstVisible * rowHeight,
        maxScrollTop: element.scrollHeight - element.clientHeight,
      };
    });
    expect(manualTarget.heldStart).toBeLessThanOrEqual(beforeManualScroll.cursorIndex);
    expect(manualTarget.heldStart + manualTarget.heldRows).toBeGreaterThan(
      beforeManualScroll.cursorIndex,
    );
    expect(manualTarget.firstVisible - beforeManualScroll.cursorIndex).toBeGreaterThan(
      CONTEXT_ROWS,
    );
    expect(manualTarget.scrollTop).toBeGreaterThanOrEqual(0);
    expect(manualTarget.scrollTop).toBeLessThanOrEqual(manualTarget.maxScrollTop);

    const manualScrollTop = await scroller.evaluate((element) => {
      const renderedRows = Array.from(element.querySelectorAll(".row"));
      const firstRow = renderedRows[0];
      if (!(element instanceof HTMLElement) || !(firstRow instanceof HTMLElement)) {
        throw new Error("manual-scroll bounded-window probe is missing");
      }
      const initialPosition = firstRow.getAttribute("aria-posinset");
      const observer = new MutationObserver(() => {
        const nextPosition = firstRow.getAttribute("aria-posinset");
        if (nextPosition !== initialPosition) {
          element.dataset.e2eBoundedRefetchPosition = nextPosition ?? "missing";
          observer.disconnect();
        }
      });
      observer.observe(firstRow, { attributes: true, attributeFilter: ["aria-posinset"] });

      const rowHeight = firstRow.getBoundingClientRect().height;
      const heldStart = Number(initialPosition) - 1;
      const visibleRows = Math.ceil(element.clientHeight / rowHeight) + 1;
      const firstVisible = heldStart + renderedRows.length - visibleRows + 1;
      const scrollTop = firstVisible * rowHeight;
      element.scrollTop = scrollTop;
      element.dispatchEvent(new Event("scroll"));
      return scrollTop;
    });
    expect(Math.abs(manualScrollTop - manualTarget.scrollTop)).toBeLessThanOrEqual(tolerance);
    await expect(
      scroller,
      "manual scrolling must force a replacement bounded window before snap-back is checked",
    ).toHaveAttribute("data-e2e-bounded-refetch-position", /\d+/, {
      timeout: ASSERT_TIMEOUT_MS,
    });
    await settlePaint();

    const afterManualRefetch = await geometry();
    const refetchedPosition = await scroller.getAttribute("data-e2e-bounded-refetch-position");
    expect(
      afterManualRefetch.cursorIndex,
      "a bounded window refresh must preserve the core cursor index",
    ).toBe(beforeManualScroll.cursorIndex);
    expect(
      Math.abs(afterManualRefetch.scrollTop - manualScrollTop),
      `same-cursor bounded-window refresh must leave manual scrollTop alone ` +
        `(target=${manualScrollTop}, actual=${afterManualRefetch.scrollTop}, ` +
        `cursor=${afterManualRefetch.cursorIndex}, heldStart=${heldStartPosition}, ` +
        `heldRows=${heldRowCount}, refetchedPosition=${refetchedPosition})`,
    ).toBeLessThanOrEqual(tolerance);

    const filter = page.getByTestId(`pane-${activeSide}-quick-filter`);
    await page.keyboard.press("Control+f");
    await expect(filter, "quick-filter command must focus the active pane filter").toBeFocused({
      timeout: ASSERT_TIMEOUT_MS,
    });
    await page.keyboard.type("zzzzzzzzzzzz");
    await expect(filter).toHaveValue("zzzzzzzzzzzz", { timeout: ASSERT_TIMEOUT_MS });
    await expect(page.getByTestId(`pane-${activeSide}-status`)).toHaveText("0 matches", {
      timeout: ASSERT_TIMEOUT_MS,
    });
    await expect(
      scroller,
      "a committed filter that hides the core cursor must project no active descendant",
    ).not.toHaveAttribute("aria-activedescendant", /.+/, { timeout: ASSERT_TIMEOUT_MS });
    await expect(cursor, "the filtered projection must contain no cursor row").toHaveCount(0, {
      timeout: ASSERT_TIMEOUT_MS,
    });

    await page.keyboard.press("Escape");
    await expect(filter).toHaveValue("", { timeout: ASSERT_TIMEOUT_MS });
    await expect(scroller, "Escape must restore focus after clearing the filter").toBeFocused({
      timeout: ASSERT_TIMEOUT_MS,
    });
    await expect(
      cursor,
      "clearing the filter must restore the same core-owned cursor index",
    ).toHaveAttribute("aria-posinset", String(beforeManualScroll.cursorIndex + 1), {
      timeout: ASSERT_TIMEOUT_MS,
    });
    await settlePaint();

    const afterFilterClear = await geometry();
    const afterFilterClearVisual = await visualGeometry();
    expect(
      afterFilterClear.scrollTop,
      "restoring the same cursor after an actual null projection must reveal it",
    ).toBeGreaterThan(tolerance);
    expect(
      afterFilterClearVisual.gapBelow,
      `restored cursor must keep four visible rows below ` +
        `(gap=${afterFilterClearVisual.gapBelow}, row=${afterFilterClearVisual.rowHeight}, ` +
        `scroll=${afterFilterClear.scrollTop})`,
    ).toBeGreaterThanOrEqual(CONTEXT_ROWS * afterFilterClearVisual.rowHeight - tolerance);
  });
});
