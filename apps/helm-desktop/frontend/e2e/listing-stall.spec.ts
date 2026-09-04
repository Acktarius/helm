/** Cancel and retry a genuinely stalled listing in the packaged Tauri webview. */
import { rm } from "node:fs/promises";

import {
  paneCancelTestId,
  paneProgressTestId,
  paneRetryTestId,
  paneRowsTestId,
  paneTestId,
} from "../src/panel/paneTestIds.ts";
import { startDesktopWithFixture, stopDesktop, type RunningDesktop } from "./helpers/app.ts";
import { createSmokeFixture, type SmokeFixture } from "./helpers/fixture.ts";
import { expect, test } from "./fixtures.ts";

const ATTACH_TIMEOUT_MS = 45_000;
const ASSERT_TIMEOUT_MS = 30_000;

let desktop: RunningDesktop | undefined;
let fixture: SmokeFixture | undefined;

test.beforeAll(async () => {
  fixture = await createSmokeFixture();
  desktop = await startDesktopWithFixture(fixture, ATTACH_TIMEOUT_MS, {
    HELM_E2E_LIST_STALL_PATH: fixture.root,
  });
});

test.afterAll(async () => {
  if (desktop) await stopDesktop(desktop.process);
  if (fixture) await rm(fixture.isolation, { recursive: true, force: true });
  desktop = undefined;
  fixture = undefined;
});

test.describe("stalled listing in the real WebKit product", () => {
  test.use({ mode: "tauri" });

  test("Cancel reaches Cancelled and Retry renders the real fixture rows", async ({
    tauriPage,
  }) => {
    test.setTimeout(120_000);
    if (!desktop || !fixture) throw new Error("helm-desktop fixture did not start");

    const page = await tauriPage.waitForWindow(
      (window) => window.label === "main" || window.visible,
      { timeout: ASSERT_TIMEOUT_MS },
    );
    const leftPane = page.getByTestId(paneTestId("left"));
    await expect(leftPane).toBeVisible({ timeout: ASSERT_TIMEOUT_MS });

    await expect(
      leftPane.getByTestId(paneProgressTestId("left")),
      "the path-scoped provider must visibly enter the working state",
    ).toBeVisible({ timeout: ASSERT_TIMEOUT_MS });

    const cancel = leftPane.getByTestId(paneCancelTestId("left"));
    await expect(cancel).toBeVisible({ timeout: ASSERT_TIMEOUT_MS });
    await expect(cancel).toHaveText("Cancel");
    await cancel.click();

    await expect(leftPane.getByTestId("pane-left-status")).toContainText(
      "Reading cancelled.",
      { timeout: ASSERT_TIMEOUT_MS },
    );
    const retry = leftPane.getByTestId(paneRetryTestId("left"));
    await expect(retry).toBeVisible({ timeout: ASSERT_TIMEOUT_MS });
    await expect(retry).toHaveText("Retry");

    const released = (await page.evaluate(
      'window.__TAURI_INTERNALS__.invoke("release_listing_stall_fault")',
    )) as boolean;
    expect(released, "the e2e-featured shell must own the active stall fault").toBe(true);

    await retry.click();

    const rows = leftPane.getByTestId(paneRowsTestId("left")).locator('[role="option"]');
    await expect(rows).toHaveCount(fixture.entryNames.length, {
      timeout: ASSERT_TIMEOUT_MS,
    });
    const renderedNames = (await page.evaluate(`(() => Array.from(
      document.querySelectorAll(
        '[data-testid="${paneRowsTestId("left")}"] [role="option"] .row__name'
      ),
      (element) => element.textContent?.trim() ?? ""
    ))()`)) as string[];
    renderedNames.sort();
    expect(renderedNames).toEqual([...fixture.entryNames].sort());
  });
});
